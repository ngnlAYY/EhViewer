use super::{
    Action, Effect, Error, LoadedTag, ProvidedSuggestion, Row, State, is_text_whitespace,
    last_word, picked_tag,
};

use Effect::{
    ApplySearch, Collapse, ConfirmDelete, DeleteKeyword, KeepProvided, RecordSearch, RunProvided,
    SetText,
};

/// A gallery's link, for which the gallery list provides "open gallery".
const LINK: &str = "https://e-hentai.org/g/1/abcdef/";
/// An online search's text with a tag before its last word.
const ONLINE: &str = "artist:\"one$\" al";

fn run(state: &mut State, action: Action) -> Vec<Effect> {
    state.update(action).expect("an accepted action")
}

fn typed(state: &mut State, text: &str) -> Vec<Effect> {
    run(
        state,
        Action::TextChanged {
            text: text.to_owned(),
        },
    )
}

fn tap(state: &mut State, row: u32, text: &str) -> Vec<Effect> {
    run(
        state,
        Action::SuggestionTapped {
            row,
            text: text.to_owned(),
        },
    )
}

fn submit(state: &mut State, text: &str) -> Vec<Effect> {
    run(
        state,
        Action::SearchSubmitted {
            text: text.to_owned(),
        },
    )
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
    text: &str,
    provided: Vec<ProvidedSuggestion>,
    history: &[&str],
    tags: &[&str],
) -> Action {
    Action::SuggestionsLoaded {
        text: text.to_owned(),
        provided,
        history: history.iter().map(|it| (*it).to_owned()).collect(),
        tags: tags.iter().map(|it| tag(it)).collect(),
    }
}

fn load(text: &str, term: Option<&str>) -> Effect {
    Effect::LoadSuggestions {
        text: text.to_owned(),
        limit: 128,
        term: term.map(str::to_owned),
    }
}

fn set_text(text: &str) -> Effect {
    SetText(text.to_owned())
}

fn row(keyword: &str, can_delete: bool) -> Row {
    Row {
        keyword: keyword.to_owned(),
        can_delete,
        ..Row::default()
    }
}

/// A local bar after "al" loaded two searches and two tags.
fn local_al() -> State {
    let mut state = State::new(true);
    typed(&mut state, "al");
    run(
        &mut state,
        loaded(
            "al",
            Vec::new(),
            &["alpine", "alpha"],
            &["artist:alan", "female:alpha"],
        ),
    );
    state
}

#[test]
fn a_text_loads_its_suggestions_in_order() {
    let mut state = State::new(true);
    assert_eq!(state.view().rows, [] as [_; 0]);
    assert_eq!(
        typed(&mut state, "one al"),
        vec![load("one al", Some("al"))]
    );
    assert_eq!(
        run(
            &mut state,
            loaded(
                "one al",
                vec![open_gallery()],
                &["one alpha"],
                &["artist:alan"]
            )
        ),
        vec![KeepProvided]
    );
    assert_eq!(
        state.view().rows,
        vec![
            Row {
                can_open_directly: true,
                ..row("Open gallery", false)
            },
            row("one alpha", true),
            row("artist:alan", false),
        ]
    );
    // No last word, no tags; an empty text loads the recent searches.
    assert_eq!(typed(&mut state, "one "), vec![load("one ", None)]);
    assert_eq!(typed(&mut state, ""), vec![load("", None)]);
}

#[test]
fn a_load_for_an_older_text_is_dropped() {
    let mut state = State::new(true);
    typed(&mut state, "a");
    typed(&mut state, "al");
    assert_eq!(
        run(&mut state, loaded("a", Vec::new(), &["alpha"], &[])),
        [] as [_; 0]
    );
    assert_eq!(state.view().rows, [] as [_; 0]);
    // Before any text, a load is out of its phase too.
    let mut early = State::new(true);
    assert_eq!(
        run(&mut early, loaded("", Vec::new(), &["alpha"], &[])),
        [] as [_; 0]
    );
    assert_eq!(early.view().rows, [] as [_; 0]);
}

#[test]
fn only_fifty_tags_show() {
    let mut state = State::new(true);
    typed(&mut state, "a");
    let names: Vec<String> = (0..60).map(|index| format!("artist:a{index}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    run(&mut state, loaded("a", Vec::new(), &[], &names));
    let rows = state.view().rows;
    assert_eq!(rows.len(), 50);
    assert_eq!(rows[49].keyword, "artist:a49");
}

#[test]
fn a_tapped_suggestion_fills_the_field_or_runs_its_own_click() {
    let mut state = local_al();
    let before = state.clone();
    assert_eq!(tap(&mut state, 0, "al"), vec![set_text("alpine")]);
    assert_eq!(tap(&mut state, 2, "al"), vec![set_text("alan ")]);
    // The tap uses the field's text at that moment.
    assert_eq!(tap(&mut state, 3, "one  al"), vec![set_text("one alpha ")]);
    assert_eq!(state, before);

    let mut offered = State::new(true);
    typed(&mut offered, LINK);
    run(&mut offered, loaded(LINK, vec![open_gallery()], &[], &[]));
    assert_eq!(tap(&mut offered, 0, LINK), vec![RunProvided { index: 0 }]);
}

#[test]
fn an_online_tag_completes_what_follows_the_last_tag() {
    let mut state = State::new(false);
    assert_eq!(typed(&mut state, ONLINE), vec![load(ONLINE, Some("al"))]);
    run(
        &mut state,
        loaded(
            ONLINE,
            Vec::new(),
            &[],
            &["artist:alan", "parody:one alpha", "artist:"],
        ),
    );
    assert_eq!(
        tap(&mut state, 0, ONLINE),
        vec![set_text("artist:\"one$\" artist:alan$ ")]
    );
    // Without a tag before it, the whole text is the word and is replaced.
    assert_eq!(
        tap(&mut state, 1, "one al"),
        vec![set_text("parody:\"one alpha$\" ")]
    );
    // A namespace leaves no space, so its tag can follow.
    assert_eq!(tap(&mut state, 2, "art"), vec![set_text("artist:")]);
}

#[test]
fn words_are_trimmed_with_the_field_whitespace() {
    assert_eq!(last_word("one \u{3000}al", true), "al");
    assert_eq!(last_word("one\u{85}al", true), "one\u{85}al");
    assert_eq!(last_word("one \u{1c}al", true), "al");
    assert_eq!(picked_tag("one\u{1c} al", "artist:alan", true), "one alan ");
    assert_eq!(
        picked_tag("one\u{85} al", "artist:alan", true),
        "one\u{85} alan "
    );
    assert!(is_text_whitespace('\u{a0}') && !is_text_whitespace('\u{85}'));
}

#[test]
fn a_search_collapses_records_and_applies_the_normalized_text() {
    let mut state = State::new(true);
    assert_eq!(
        submit(&mut state, "  gamma   delta "),
        vec![
            Collapse,
            RecordSearch("gamma delta".to_owned()),
            ApplySearch("gamma delta".to_owned()),
        ]
    );
    assert_eq!(
        submit(&mut state, "   "),
        vec![Collapse, ApplySearch(String::new())]
    );
}

#[test]
fn deleting_a_search_asks_then_deletes_and_reloads() {
    let mut state = local_al();
    let before = state.clone();
    assert_eq!(
        run(&mut state, Action::DeleteTapped { row: 1 }),
        vec![ConfirmDelete("alpha".to_owned())]
    );
    assert_eq!(state, before);
    assert_eq!(
        run(
            &mut state,
            Action::DeleteConfirmed {
                text: "alpha".to_owned()
            }
        ),
        vec![DeleteKeyword("alpha".to_owned()), load("al", Some("al"))]
    );
    // Before any text there is nothing to reload.
    assert_eq!(
        run(
            &mut State::new(true),
            Action::DeleteConfirmed {
                text: "alpha".to_owned()
            }
        ),
        vec![DeleteKeyword("alpha".to_owned())]
    );
}

#[test]
fn taps_on_missing_or_undeletable_rows_are_refused() {
    let mut state = local_al();
    assert_eq!(
        state.update(Action::SuggestionTapped {
            row: 4,
            text: "al".to_owned()
        }),
        Err(Error::UnknownRow(4))
    );
    assert_eq!(
        state.update(Action::DeleteTapped { row: 9 }),
        Err(Error::UnknownRow(9))
    );
    assert_eq!(
        state.update(Action::DeleteTapped { row: 2 }),
        Err(Error::NotDeletable(2))
    );
}

#[test]
fn a_load_with_more_history_than_asked_for_is_refused() {
    let mut state = State::new(true);
    let too_many: Vec<String> = (0..129).map(|index| format!("q{index}")).collect();
    assert_eq!(
        state.update(Action::SuggestionsLoaded {
            text: "al".to_owned(),
            provided: Vec::new(),
            history: too_many,
            tags: Vec::new(),
        }),
        Err(Error::TooMuchHistory)
    );
}

#[test]
fn errors_say_what_was_refused() {
    assert_eq!(
        Error::TooMuchHistory.to_string(),
        "more than 128 recorded searches"
    );
    assert_eq!(Error::UnknownRow(4).to_string(), "no suggestion row 4");
    assert_eq!(
        Error::NotDeletable(2).to_string(),
        "suggestion row 2 cannot be deleted"
    );
}
