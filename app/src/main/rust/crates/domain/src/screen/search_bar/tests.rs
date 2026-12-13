use super::{
    LoadedTag, ProvidedSuggestion, SearchBarAction, SearchBarEffect, SearchBarEffectKind,
    SearchBarPlan, SearchBarRequest, SearchBarRow, build_envelope, is_kotlin_whitespace, last_word,
    picked_tag,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use SearchBarAction::{
    DeleteConfirmed, DeleteTapped, SearchSubmitted, Start, SuggestionTapped, SuggestionsLoaded,
    TextChanged,
};
use SearchBarEffectKind::{
    ApplySearch, Collapse, ConfirmDelete, DeleteKeyword, KeepProvided, LoadSuggestions,
    RecordSearch, RunProvided, SetText,
};

/// A gallery's link, for which the gallery list provides "open gallery".
const LINK: &str = "https://e-hentai.org/g/1/abcdef/";
/// An online search's text with a tag before its last word.
const ONLINE: &str = "artist:\"one$\" al";

fn request(action: SearchBarAction, state: Option<&ByteBuf>) -> SearchBarRequest {
    SearchBarRequest {
        version: 1,
        state: state.cloned(),
        action,
        local_search: false,
        text: None,
        row: None,
        provided: Vec::new(),
        history: Vec::new(),
        tags: Vec::new(),
    }
}

fn with_text(action: SearchBarAction, state: &ByteBuf, text: &str) -> SearchBarRequest {
    SearchBarRequest {
        text: Some(text.to_owned()),
        ..request(action, Some(state))
    }
}

fn with_row(action: SearchBarAction, state: &ByteBuf, row: u32) -> SearchBarRequest {
    SearchBarRequest {
        row: Some(row),
        ..request(action, Some(state))
    }
}

fn tapped(state: &ByteBuf, row: u32, text: &str) -> SearchBarRequest {
    SearchBarRequest {
        row: Some(row),
        ..with_text(SuggestionTapped, state, text)
    }
}

fn open_gallery() -> ProvidedSuggestion {
    ProvidedSuggestion {
        keyword: "Open gallery".to_owned(),
        can_open_directly: true,
        ..ProvidedSuggestion::default()
    }
}

fn tag(tag: &str) -> LoadedTag {
    LoadedTag {
        tag: tag.to_owned(),
        hint: None,
    }
}

fn loaded(
    state: &ByteBuf,
    text: &str,
    provided: Vec<ProvidedSuggestion>,
    history: &[&str],
    tags: &[&str],
) -> SearchBarRequest {
    SearchBarRequest {
        provided,
        history: history.iter().map(|it| (*it).to_owned()).collect(),
        tags: tags.iter().map(|it| tag(it)).collect(),
        ..with_text(SuggestionsLoaded, state, text)
    }
}

fn answer(request: &SearchBarRequest) -> SearchBarPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "searchBarScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &SearchBarRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start(local: bool) -> SearchBarPlan {
    answer(&SearchBarRequest {
        local_search: local,
        ..request(Start, None)
    })
}

fn effect(kind: SearchBarEffectKind, text: Option<&str>) -> SearchBarEffect {
    SearchBarEffect {
        kind,
        text: text.map(str::to_owned),
        index: None,
        limit: None,
        term: None,
    }
}

fn load(text: &str, term: Option<&str>) -> SearchBarEffect {
    SearchBarEffect {
        limit: Some(128),
        term: term.map(str::to_owned),
        ..effect(LoadSuggestions, Some(text))
    }
}

fn row(keyword: &str, can_delete: bool) -> SearchBarRow {
    SearchBarRow {
        keyword: keyword.to_owned(),
        can_delete,
        ..SearchBarRow::default()
    }
}

/// The bar after "al" loaded two searches and two tags.
fn local_al() -> SearchBarPlan {
    let typed = answer(&with_text(TextChanged, &start(true).state, "al"));
    answer(&loaded(
        &typed.state,
        "al",
        Vec::new(),
        &["alpine", "alpha"],
        &["artist:alan", "female:alpha"],
    ))
}

#[test]
fn a_text_loads_its_suggestions_in_the_original_order() {
    let fresh = start(true);
    assert!(fresh.view.rows.is_empty() && fresh.effects.is_empty());
    let typed = answer(&with_text(TextChanged, &fresh.state, "one al"));
    assert_eq!(typed.effects, vec![load("one al", Some("al"))]);
    let shown = answer(&loaded(
        &typed.state,
        "one al",
        vec![open_gallery()],
        &["one alpha"],
        &["artist:alan"],
    ));
    assert_eq!(shown.effects, vec![effect(KeepProvided, None)]);
    assert_eq!(
        shown.view.rows,
        vec![
            SearchBarRow {
                can_open_directly: true,
                ..row("Open gallery", false)
            },
            row("one alpha", true),
            row("artist:alan", false),
        ]
    );
    // No last word, no tags; an empty text loads the recent searches.
    let spaced = answer(&with_text(TextChanged, &shown.state, "one "));
    assert_eq!(spaced.effects, vec![load("one ", None)]);
    assert_eq!(
        answer(&with_text(TextChanged, &shown.state, "")).effects,
        vec![load("", None)]
    );
}

#[test]
fn a_load_for_an_older_text_is_dropped() {
    let typed = answer(&with_text(TextChanged, &start(true).state, "a"));
    let newer = answer(&with_text(TextChanged, &typed.state, "al"));
    let stale = answer(&loaded(&newer.state, "a", Vec::new(), &["alpha"], &[]));
    assert!(stale.effects.is_empty() && stale.view.rows.is_empty());
    // Before any text, a load is out of its phase too.
    let early = answer(&loaded(&start(true).state, "", Vec::new(), &["alpha"], &[]));
    assert!(early.effects.is_empty() && early.view.rows.is_empty());
}

#[test]
fn only_fifty_tags_show() {
    let typed = answer(&with_text(TextChanged, &start(true).state, "a"));
    let names: Vec<String> = (0..60).map(|index| format!("artist:a{index}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let shown = answer(&loaded(&typed.state, "a", Vec::new(), &[], &names));
    assert_eq!(shown.view.rows.len(), 50);
    assert_eq!(shown.view.rows[49].keyword, "artist:a49");
}

#[test]
fn a_tapped_suggestion_fills_the_field_or_runs_its_own_click() {
    let shown = local_al();
    let state = &shown.state;
    assert_eq!(
        answer(&tapped(state, 0, "al")).effects,
        vec![effect(SetText, Some("alpine"))]
    );
    assert_eq!(
        answer(&tapped(state, 2, "al")).effects,
        vec![effect(SetText, Some("alan "))]
    );
    // The tap uses the field's text at that moment.
    assert_eq!(
        answer(&tapped(state, 3, "one  al")).effects,
        vec![effect(SetText, Some("one alpha "))]
    );
    let typed = answer(&with_text(TextChanged, &start(true).state, LINK));
    let offered = answer(&loaded(&typed.state, LINK, vec![open_gallery()], &[], &[]));
    assert_eq!(
        answer(&tapped(&offered.state, 0, LINK)).effects,
        vec![SearchBarEffect {
            index: Some(0),
            ..effect(RunProvided, None)
        }]
    );
    assert_eq!(answer(&tapped(state, 0, "al")).state, shown.state);
}

#[test]
fn an_online_tag_completes_what_follows_the_last_tag() {
    let typed = answer(&with_text(TextChanged, &start(false).state, ONLINE));
    assert_eq!(typed.effects, vec![load(ONLINE, Some("al"))]);
    let shown = answer(&loaded(
        &typed.state,
        ONLINE,
        Vec::new(),
        &[],
        &["artist:alan", "parody:one alpha", "artist:"],
    ));
    let pick = |row, text: &str| answer(&tapped(&shown.state, row, text)).effects;
    assert_eq!(
        pick(0, ONLINE),
        vec![effect(SetText, Some("artist:\"one$\" artist:alan$ "))]
    );
    // Without a tag before it, the whole text is the word and is replaced.
    assert_eq!(
        pick(1, "one al"),
        vec![effect(SetText, Some("parody:\"one alpha$\" "))]
    );
    // A namespace leaves no space, so its tag can follow.
    assert_eq!(pick(2, "art"), vec![effect(SetText, Some("artist:"))]);
}

#[test]
fn words_are_trimmed_as_kotlin_trims() {
    assert_eq!(last_word("one \u{3000}al", true), "al");
    assert_eq!(last_word("one\u{85}al", true), "one\u{85}al");
    assert_eq!(last_word("one \u{1c}al", true), "al");
    assert_eq!(picked_tag("one\u{1c} al", "artist:alan", true), "one alan ");
    assert_eq!(
        picked_tag("one\u{85} al", "artist:alan", true),
        "one\u{85} alan "
    );
    assert!(is_kotlin_whitespace('\u{a0}') && !is_kotlin_whitespace('\u{85}'));
}

#[test]
fn a_search_collapses_records_and_applies_the_normalized_text() {
    let fresh = start(true).state;
    assert_eq!(
        answer(&with_text(SearchSubmitted, &fresh, "  gamma   delta ")).effects,
        vec![
            effect(Collapse, None),
            effect(RecordSearch, Some("gamma delta")),
            effect(ApplySearch, Some("gamma delta")),
        ]
    );
    assert_eq!(
        answer(&with_text(SearchSubmitted, &fresh, "   ")).effects,
        vec![effect(Collapse, None), effect(ApplySearch, Some(""))]
    );
}

#[test]
fn deleting_a_search_asks_then_deletes_and_reloads() {
    let shown = local_al();
    let asked = answer(&with_row(DeleteTapped, &shown.state, 1));
    assert_eq!(asked.effects, vec![effect(ConfirmDelete, Some("alpha"))]);
    assert_eq!(asked.state, shown.state);
    let deleted = answer(&with_text(DeleteConfirmed, &shown.state, "alpha"));
    assert_eq!(
        deleted.effects,
        vec![effect(DeleteKeyword, Some("alpha")), load("al", Some("al"))]
    );
    // Before any text there is nothing to reload.
    assert_eq!(
        answer(&with_text(DeleteConfirmed, &start(true).state, "alpha")).effects,
        vec![effect(DeleteKeyword, Some("alpha"))]
    );
}

#[test]
fn malformed_requests_are_rejected() {
    let invalid = RustError::Error("Invalid search bar request".to_owned());
    let shown = local_al().state;
    let fresh = start(true).state;
    let too_many: Vec<String> = (0..129).map(|index| format!("q{index}")).collect();
    let cases = [
        SearchBarRequest {
            version: 2,
            ..request(Start, None)
        },
        request(Start, Some(&fresh)),
        SearchBarRequest {
            text: Some("al".to_owned()),
            ..request(TextChanged, None)
        },
        request(TextChanged, Some(&fresh)),
        SearchBarRequest {
            local_search: true,
            ..with_text(TextChanged, &fresh, "al")
        },
        SearchBarRequest {
            history: vec!["alpha".to_owned()],
            ..with_text(TextChanged, &fresh, "al")
        },
        SearchBarRequest {
            row: Some(0),
            ..with_text(SearchSubmitted, &fresh, "al")
        },
        with_text(DeleteTapped, &shown, "al"),
        request(SuggestionTapped, Some(&shown)),
        tapped(&shown, 4, "al"),
        with_row(DeleteTapped, &shown, 2),
        with_row(DeleteTapped, &shown, 9),
        SearchBarRequest {
            history: too_many,
            ..with_text(SuggestionsLoaded, &fresh, "al")
        },
    ];
    for request in cases {
        assert_eq!(rejection(&request), invalid, "{request:?}");
    }
    assert_eq!(
        rejection(&with_text(TextChanged, &ByteBuf::from(vec![0xff]), "al")),
        RustError::Error("Invalid search bar state".to_owned())
    );
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// A step after `start`, as the Kotlin tests send it.
#[derive(Clone)]
enum Step {
    Text(&'static str),
    Loaded(
        &'static str,
        bool,
        &'static [&'static str],
        &'static [&'static str],
    ),
    Tap(u32, &'static str),
    Submit(&'static str),
    DeleteTap(u32),
    DeleteConfirm(&'static str),
}

/// The sequences the Kotlin controller and bridge tests send: whether the
/// search is local, and its steps.
fn chains() -> Vec<(&'static str, bool, Vec<Step>)> {
    use Step::{DeleteConfirm, DeleteTap, Loaded, Submit, Tap, Text};
    let tags: &'static [&'static str] = &["artist:alan", "female:alpha"];
    vec![
        (
            "local",
            true,
            vec![
                Text("al"),
                Loaded("al", false, &["alpine", "alpha"], tags),
                Tap(2, "al"),
                Tap(0, "al"),
                DeleteTap(1),
                DeleteConfirm("alpha"),
                Loaded("al", false, &["alpine"], tags),
            ],
        ),
        (
            "provided",
            true,
            vec![Text(LINK), Loaded(LINK, true, &[], &[]), Tap(0, LINK)],
        ),
        (
            "submit",
            true,
            vec![Submit("  gamma   delta "), Submit("   ")],
        ),
        (
            "online",
            false,
            vec![
                Text(ONLINE),
                Loaded(ONLINE, false, &[], &["artist:alan"]),
                Tap(0, ONLINE),
            ],
        ),
    ]
}

fn wire_cases() -> Vec<(String, SearchBarRequest)> {
    let mut cases = vec![
        (
            "start".to_owned(),
            SearchBarRequest {
                local_search: true,
                ..request(Start, None)
            },
        ),
        ("startOnline".to_owned(), request(Start, None)),
    ];
    for (name, local, steps) in chains() {
        let mut state = start(local).state;
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Text(text) => with_text(TextChanged, &state, text),
                Step::Loaded(text, provided, history, tags) => loaded(
                    &state,
                    text,
                    if provided {
                        vec![open_gallery()]
                    } else {
                        Vec::new()
                    },
                    history,
                    tags,
                ),
                Step::Tap(row, text) => tapped(&state, row, text),
                Step::Submit(text) => with_text(SearchSubmitted, &state, text),
                Step::DeleteTap(row) => with_row(DeleteTapped, &state, row),
                Step::DeleteConfirm(text) => with_text(DeleteConfirmed, &state, text),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        SearchBarRequest {
            version: 2,
            ..request(Start, None)
        },
    ));
    cases.push((
        "badState".to_owned(),
        with_text(TextChanged, &ByteBuf::from(vec![0xff]), "al"),
    ));
    cases
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    let mut seen = Vec::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<SearchBarRequest>(&request_cbor).expect("decodes"),
            request
        );
        // Kotlin finds an answer by its request, so each request appears once.
        if seen.contains(&request_cbor) {
            continue;
        }
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
        seen.push(request_cbor);
    }
    let committed = include_str!("../../../test_data/search_bar_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
