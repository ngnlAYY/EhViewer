use super::{
    ErrorText, ProgressScreenAction, ProgressScreenEffect, ProgressScreenEffectKind,
    ProgressScreenOutcome, ProgressScreenPlan, ProgressScreenRequest, ProgressScreenView,
    ProgressState, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use ProgressScreenAction::{Launched, Restore, Retry, Start, TokenCompleted};
use ProgressScreenEffectKind::{OpenGallery, RequestToken};
use ProgressScreenOutcome::{Accepted, Cancelled, Failed};

/// The link the Kotlin tests open.
const GID: i64 = 2_000_000;
const TOKEN: &str = "0123456789";
const PAGE: i32 = 3;
/// `error_something_wrong_happened` in English, as the Kotlin tests read it.
const WRONG: &str = "Something wrong happened";
/// A failed request's text in the Kotlin tests.
const FAILURE: &str = "Request failed";

fn request(action: ProgressScreenAction, state: Option<&ByteBuf>) -> ProgressScreenRequest {
    ProgressScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        gid: None,
        token: None,
        page: None,
        message: None,
        message_blank: false,
        job: None,
        outcome: None,
    }
}

fn start_request(gid: i64, token: &str, page: i32) -> ProgressScreenRequest {
    ProgressScreenRequest {
        gid: Some(gid),
        token: Some(token.to_owned()),
        page: Some(page),
        ..request(Start, None)
    }
}

/// `text` with its blankness, as Kotlin's `isBlank` says for the tests' texts.
fn with_text(request: ProgressScreenRequest, text: &str) -> ProgressScreenRequest {
    ProgressScreenRequest {
        message: Some(text.to_owned()),
        message_blank: text.trim().is_empty(),
        ..request
    }
}

fn launched(state: &ByteBuf) -> ProgressScreenRequest {
    with_text(request(Launched, Some(state)), WRONG)
}

fn retry(state: &ByteBuf) -> ProgressScreenRequest {
    with_text(request(Retry, Some(state)), WRONG)
}

fn completed(state: &ByteBuf, job: u64, outcome: ProgressScreenOutcome) -> ProgressScreenRequest {
    ProgressScreenRequest {
        job: Some(job),
        outcome: Some(outcome),
        ..request(TokenCompleted, Some(state))
    }
}

fn failed(state: &ByteBuf, job: u64, text: &str) -> ProgressScreenRequest {
    with_text(completed(state, job, Failed), text)
}

fn answer(request: &ProgressScreenRequest) -> ProgressScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "progressScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &ProgressScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start(gid: i64, token: &str, page: i32) -> ProgressScreenPlan {
    answer(&start_request(gid, token, page))
}

const fn effect(kind: ProgressScreenEffectKind, job: u64) -> ProgressScreenEffect {
    ProgressScreenEffect { kind, job }
}

const SPINNER: ProgressScreenView = ProgressScreenView { error: None };

fn error(text: &str) -> ProgressScreenView {
    ProgressScreenView {
        error: Some(text.to_owned()),
    }
}

/// A valid link, launched: its first token request is running.
fn requesting() -> ProgressScreenPlan {
    answer(&launched(&start(GID, TOKEN, PAGE).state))
}

#[test]
fn a_new_screen_shows_the_spinner_until_its_effect_starts() {
    let plan = start(GID, TOKEN, PAGE);
    assert_eq!(plan.view, SPINNER);
    assert!(plan.effects.is_empty());
    let running = answer(&launched(&plan.state));
    assert_eq!(running.view, SPINNER);
    assert_eq!(running.effects, vec![effect(RequestToken, 1)]);
}

#[test]
fn each_invalid_argument_shows_the_error_without_a_request() {
    for (gid, token, page) in [(-1, TOKEN, PAGE), (GID, "invalid", PAGE), (GID, TOKEN, -1)] {
        let plan = answer(&launched(&start(gid, token, page).state));
        assert_eq!(plan.view, error(WRONG), "{gid} {token} {page}");
        assert!(plan.effects.is_empty());
        // A click empties the error and checks again.
        let again = answer(&retry(&plan.state));
        assert_eq!((again.view, again.effects), (error(WRONG), Vec::new()));
    }
    // Other negative values and an empty token are not invalid.
    let other = answer(&launched(&start(-2, "", -2).state));
    assert_eq!(other.effects, vec![effect(RequestToken, 1)]);
}

#[test]
fn a_token_replaces_the_screen_with_the_gallery() {
    let running = requesting();
    let done = answer(&completed(&running.state, 1, Accepted));
    assert_eq!(done.effects, vec![effect(OpenGallery, 1)]);
    assert_eq!(done.view, SPINNER);
    let again = answer(&completed(&done.state, 1, Accepted));
    assert!(again.effects.is_empty());
}

#[test]
fn a_failure_shows_its_text_and_a_click_asks_again() {
    let shown = answer(&failed(&requesting().state, 1, FAILURE));
    assert_eq!(shown.view, error(FAILURE));
    assert!(shown.effects.is_empty());
    // The original's effect runs again for the new text and does nothing.
    let launched_again = answer(&launched(&shown.state));
    assert_eq!(
        (launched_again.view, launched_again.effects),
        (error(FAILURE), Vec::new())
    );
    let retried = answer(&retry(&shown.state));
    assert_eq!(retried.view, SPINNER);
    assert_eq!(retried.effects, vec![effect(RequestToken, 2)]);
}

#[test]
fn blank_or_empty_failures_leave_the_spinner() {
    let blank = answer(&failed(&requesting().state, 1, " "));
    assert_eq!(blank.view, SPINNER);
    // Nothing can be clicked, and a recreated screen does not ask again.
    assert!(answer(&retry(&blank.state)).effects.is_empty());
    let restored = answer(&request(Restore, Some(&blank.state)));
    assert!(answer(&launched(&restored.state)).effects.is_empty());

    let empty = answer(&failed(&requesting().state, 1, ""));
    assert_eq!(empty.view, SPINNER);
    assert!(answer(&retry(&empty.state)).effects.is_empty());
    assert!(answer(&launched(&empty.state)).effects.is_empty());
    // A recreated screen asks again, as the original's effect did.
    let restored = answer(&request(Restore, Some(&empty.state)));
    assert_eq!(
        answer(&launched(&restored.state)).effects,
        vec![effect(RequestToken, 2)]
    );
}

#[test]
fn a_cancelled_request_changes_nothing_else() {
    let running = requesting();
    let cancelled = answer(&completed(&running.state, 1, Cancelled));
    assert_eq!(cancelled.view, SPINNER);
    assert!(cancelled.effects.is_empty());
    assert!(answer(&retry(&cancelled.state)).effects.is_empty());
}

#[test]
fn an_empty_invalid_text_leaves_the_spinner() {
    let state = start(-1, TOKEN, PAGE).state;
    let plan = answer(&with_text(request(Launched, Some(&state)), ""));
    assert_eq!(plan.view, SPINNER);
    assert!(plan.effects.is_empty());
}

#[test]
fn a_recreated_screen_drops_its_request_and_asks_again() {
    let running = requesting();
    let restored = answer(&request(Restore, Some(&running.state)));
    assert_eq!(restored.view, SPINNER);
    assert!(restored.effects.is_empty());
    let stale = answer(&completed(&restored.state, 1, Accepted));
    assert!(stale.effects.is_empty());
    let again = answer(&launched(&restored.state));
    assert_eq!(again.effects, vec![effect(RequestToken, 2)]);
    // A second launch while that request runs asks nothing more.
    assert!(answer(&launched(&again.state)).effects.is_empty());
    // A shown error survives recreation.
    let shown = answer(&failed(&again.state, 2, FAILURE));
    let kept = answer(&request(Restore, Some(&shown.state)));
    assert_eq!(kept.view, error(FAILURE));
}

fn stored(error: ErrorText, job: Option<u64>, last_job: u64) -> ByteBuf {
    ByteBuf::from(
        serde_cbor::to_vec(&ProgressState {
            gid: GID,
            token: TOKEN.to_owned(),
            page: PAGE,
            error,
            launched: true,
            job,
            last_job,
        })
        .expect("encodes"),
    )
}

#[test]
fn malformed_requests_are_rejected() {
    let invalid = RustError::Error("Invalid progress screen request".to_owned());
    let fresh = start(GID, TOKEN, PAGE).state;
    let running = requesting().state;
    let cases = [
        (
            ProgressScreenRequest {
                version: 2,
                ..start_request(GID, TOKEN, PAGE)
            },
            &invalid,
        ),
        (request(Start, None), &invalid),
        (
            ProgressScreenRequest {
                page: None,
                ..start_request(GID, TOKEN, PAGE)
            },
            &invalid,
        ),
        (
            ProgressScreenRequest {
                state: Some(fresh.clone()),
                ..start_request(GID, TOKEN, PAGE)
            },
            &invalid,
        ),
        (with_text(start_request(GID, TOKEN, PAGE), WRONG), &invalid),
        (request(Restore, None), &invalid),
        (
            ProgressScreenRequest {
                gid: Some(GID),
                ..request(Restore, Some(&fresh))
            },
            &invalid,
        ),
        (with_text(request(Restore, Some(&fresh)), WRONG), &invalid),
        (request(Launched, Some(&fresh)), &invalid),
        (request(Retry, Some(&fresh)), &invalid),
        (
            ProgressScreenRequest {
                job: Some(1),
                ..launched(&fresh)
            },
            &invalid,
        ),
        (
            ProgressScreenRequest {
                token: Some(TOKEN.to_owned()),
                ..retry(&fresh)
            },
            &invalid,
        ),
        (
            ProgressScreenRequest {
                message_blank: false,
                ..with_text(request(Launched, Some(&fresh)), "")
            },
            &invalid,
        ),
        (
            ProgressScreenRequest {
                message_blank: true,
                ..request(Launched, Some(&fresh))
            },
            &invalid,
        ),
        (completed(&running, 1, Failed), &invalid),
        (
            with_text(completed(&running, 1, Accepted), FAILURE),
            &invalid,
        ),
        (
            ProgressScreenRequest {
                job: None,
                ..completed(&running, 1, Cancelled)
            },
            &invalid,
        ),
        (
            ProgressScreenRequest {
                outcome: None,
                ..completed(&running, 1, Cancelled)
            },
            &invalid,
        ),
        (
            ProgressScreenRequest {
                page: Some(PAGE),
                ..completed(&running, 1, Cancelled)
            },
            &invalid,
        ),
    ];
    for (request, error) in cases {
        assert_eq!(&rejection(&request), error, "{request:?}");
    }
}

#[test]
fn malformed_states_are_rejected() {
    let bad_state = RustError::Error("Invalid progress screen state".to_owned());
    let unshown = ErrorText {
        text: String::new(),
        shown: true,
    };
    for state in [
        ByteBuf::from(vec![0xff]),
        stored(ErrorText::default(), Some(2), 1),
        stored(ErrorText::default(), Some(0), 1),
        stored(unshown, None, 0),
    ] {
        assert_eq!(rejection(&launched(&state)), bad_state, "{state:?}");
    }
    // A stored running job round-trips.
    let state = stored(ErrorText::default(), Some(2), 2);
    let done = answer(&completed(&state, 2, Accepted));
    assert_eq!(done.effects, vec![effect(OpenGallery, 2)]);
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
    Launched,
    Retry,
    Restore,
    Completed(u64, ProgressScreenOutcome),
    Failed(u64, &'static str),
}

/// A link's gallery id, token and page.
type Link = (i64, &'static str, i32);

/// A named sequence of steps from a link.
type Chain = (&'static str, Link, Vec<Step>);

/// The sequences the Kotlin screen, controller and bridge tests send, from
/// the link each starts with.
fn chains() -> Vec<Chain> {
    use Step::{Completed, Launched, Restore, Retry};
    let valid = (GID, TOKEN, PAGE);
    vec![
        ("invalidGid", (-1, TOKEN, PAGE), vec![Launched, Retry]),
        ("invalidToken", (GID, "invalid", PAGE), vec![Launched]),
        ("invalidPage", (GID, TOKEN, -1), vec![Launched]),
        ("accepted", valid, vec![Launched, Completed(1, Accepted)]),
        (
            "failed",
            valid,
            vec![
                Launched,
                Step::Failed(1, FAILURE),
                Retry,
                Completed(2, Cancelled),
            ],
        ),
        (
            "blank",
            valid,
            vec![Launched, Step::Failed(1, " "), Retry, Restore, Launched],
        ),
        (
            "empty",
            valid,
            vec![Launched, Step::Failed(1, ""), Restore, Launched],
        ),
        ("cancelled", valid, vec![Launched, Completed(1, Cancelled)]),
        (
            "restore",
            valid,
            vec![
                Launched,
                Restore,
                Launched,
                Completed(1, Accepted),
                Completed(2, Accepted),
            ],
        ),
    ]
}

fn wire_cases() -> Vec<(String, ProgressScreenRequest)> {
    let mut cases = Vec::new();
    for (name, (gid, token, page), steps) in chains() {
        let first = start_request(gid, token, page);
        let mut state = answer(&first).state;
        cases.push((format!("{name}0"), first));
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Launched => launched(&state),
                Step::Retry => retry(&state),
                Step::Restore => request(Restore, Some(&state)),
                Step::Completed(job, outcome) => completed(&state, job, outcome),
                Step::Failed(job, text) => failed(&state, job, text),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        ProgressScreenRequest {
            version: 2,
            ..start_request(GID, TOKEN, PAGE)
        },
    ));
    cases.push(("badState".to_owned(), launched(&ByteBuf::from(vec![0xff]))));
    cases
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    let mut seen = Vec::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<ProgressScreenRequest>(&request_cbor).expect("decodes"),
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
    let committed = include_str!("../../../test_data/progress_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
