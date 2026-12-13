use super::{
    HistoryEmptyHint, HistoryScreenAction, HistoryScreenEffect, HistoryScreenPlan,
    HistoryScreenRequest, HistoryScreenView, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use HistoryScreenAction::{
    ClearConfirmed, ClearTapped, GalleryDismissed, Restore, SearchApplied, Start,
};
use HistoryScreenEffect::{ClearHistory, ConfirmClear, DeleteGallery, RefreshList};

/// The keyword the Kotlin tests search for.
const KEYWORD: &str = "Third";

fn request(action: HistoryScreenAction, state: Option<&ByteBuf>) -> HistoryScreenRequest {
    HistoryScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        keyword: None,
    }
}

fn searched(state: &ByteBuf, keyword: &str) -> HistoryScreenRequest {
    HistoryScreenRequest {
        keyword: Some(keyword.to_owned()),
        ..request(SearchApplied, Some(state))
    }
}

fn answer(request: &HistoryScreenRequest) -> HistoryScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "historyScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &HistoryScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start() -> HistoryScreenPlan {
    answer(&request(Start, None))
}

fn whole() -> HistoryScreenView {
    HistoryScreenView {
        search: None,
        empty_hint: HistoryEmptyHint::NoHistory,
    }
}

fn searching(keyword: &str) -> HistoryScreenView {
    HistoryScreenView {
        search: Some(keyword.to_owned()),
        empty_hint: HistoryEmptyHint::NoMatch,
    }
}

#[test]
fn a_new_screen_pages_the_whole_history() {
    let plan = start();
    assert_eq!(plan.view, whole());
    assert!(plan.effects.is_empty());
}

#[test]
fn a_search_keeps_its_keyword_and_refreshes_the_list() {
    let fresh = start().state;
    let search = answer(&searched(&fresh, KEYWORD));
    assert_eq!(search.view, searching(KEYWORD));
    assert_eq!(search.effects, vec![RefreshList]);
    // The same keyword again still refreshes, as the original did.
    let again = answer(&searched(&search.state, KEYWORD));
    assert_eq!(
        (again.view, again.effects),
        (searching(KEYWORD), vec![RefreshList])
    );
    assert_eq!(again.state, search.state);
    // An empty keyword returns to the whole history.
    let cleared = answer(&searched(&search.state, ""));
    assert_eq!(
        (cleared.view, cleared.effects),
        (whole(), vec![RefreshList])
    );
    assert_eq!(cleared.state, fresh);
    // Blanks are a keyword, as the original only tested for emptiness.
    assert_eq!(answer(&searched(&fresh, " ")).view, searching(" "));
}

#[test]
fn a_recreated_screen_keeps_its_keyword() {
    let search = answer(&searched(&start().state, KEYWORD));
    let restored = answer(&request(Restore, Some(&search.state)));
    assert_eq!(restored.view, searching(KEYWORD));
    assert!(restored.effects.is_empty());
    assert_eq!(restored.state, search.state);
}

#[test]
fn clearing_asks_first_and_a_swipe_deletes() {
    let search = answer(&searched(&start().state, KEYWORD)).state;
    for (action, effect) in [
        (ClearTapped, ConfirmClear),
        (ClearConfirmed, ClearHistory),
        (GalleryDismissed, DeleteGallery),
    ] {
        let plan = answer(&request(action, Some(&search)));
        assert_eq!(plan.effects, vec![effect], "{action:?}");
        assert_eq!(
            (plan.view, plan.state.clone()),
            (searching(KEYWORD), search.clone())
        );
    }
}

#[test]
fn malformed_requests_and_states_are_rejected() {
    let invalid = RustError::Error("Invalid history screen request".to_owned());
    let bad_state = RustError::Error("Invalid history screen state".to_owned());
    let fresh = start().state;
    let cases = [
        (
            HistoryScreenRequest {
                version: 2,
                ..request(Start, None)
            },
            &invalid,
        ),
        (request(Start, Some(&fresh)), &invalid),
        (request(ClearTapped, None), &invalid),
        (request(SearchApplied, Some(&fresh)), &invalid),
        (
            HistoryScreenRequest {
                keyword: Some(KEYWORD.to_owned()),
                ..request(GalleryDismissed, Some(&fresh))
            },
            &invalid,
        ),
        (
            request(Restore, Some(&ByteBuf::from(vec![0xff]))),
            &bad_state,
        ),
    ];
    for (request, error) in cases {
        assert_eq!(&rejection(&request), error, "{request:?}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// A step after `start`, as the Kotlin tests send it.
#[derive(Clone, Copy)]
enum Step {
    Do(HistoryScreenAction),
    Search(&'static str),
}

/// The sequences the Kotlin controller and bridge tests send.
fn chains() -> Vec<(&'static str, Vec<Step>)> {
    use Step::{Do, Search};
    vec![
        ("search", vec![Search(KEYWORD), Do(Restore), Search("")]),
        ("clear", vec![Do(ClearTapped), Do(ClearConfirmed)]),
        ("swipe", vec![Do(GalleryDismissed)]),
    ]
}

fn wire_cases() -> Vec<(String, HistoryScreenRequest)> {
    let mut cases = vec![("start".to_owned(), request(Start, None))];
    let fresh = start().state;
    for (name, steps) in chains() {
        let mut state = fresh.clone();
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Do(action) => request(action, Some(&state)),
                Step::Search(keyword) => searched(&state, keyword),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        HistoryScreenRequest {
            version: 2,
            ..request(Start, None)
        },
    ));
    cases.push((
        "badState".to_owned(),
        request(Restore, Some(&ByteBuf::from(vec![0xff]))),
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
            serde_cbor::from_slice::<HistoryScreenRequest>(&request_cbor).expect("decodes"),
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
    let committed = include_str!("../../../test_data/history_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
