use super::{
    SecurityScreenAction, SecurityScreenEffect, SecurityScreenPlan, SecurityScreenRequest,
    SecurityScreenView, SecurityState, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use SecurityScreenAction::{AuthenticationFinished, Paused, Resumed, Start, WindowFocused};
use SecurityScreenEffect::{LaunchAuthentication, ReportError};

/// The Kotlin tests' clock: it first reads one second, in nanoseconds.
const T0: i64 = SECOND;
const SECOND: i64 = 1_000_000_000;
const MINUTE: i64 = 60 * SECOND;

const LOCKED: SecurityScreenView = SecurityScreenView { locked: true };
const UNLOCKED: SecurityScreenView = SecurityScreenView { locked: false };

fn request(action: SecurityScreenAction, state: Option<&ByteBuf>) -> SecurityScreenRequest {
    SecurityScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        security: false,
        delay_minutes: None,
        now: None,
        succeeded: false,
    }
}

fn start_request(security: bool, now: i64) -> SecurityScreenRequest {
    SecurityScreenRequest {
        security,
        now: Some(now),
        ..request(Start, None)
    }
}

fn resumed(state: &ByteBuf, security: bool, delay_minutes: i32, now: i64) -> SecurityScreenRequest {
    SecurityScreenRequest {
        security,
        delay_minutes: Some(delay_minutes),
        now: Some(now),
        ..request(Resumed, Some(state))
    }
}

fn paused(state: &ByteBuf, now: i64) -> SecurityScreenRequest {
    SecurityScreenRequest {
        now: Some(now),
        ..request(Paused, Some(state))
    }
}

fn finished(state: &ByteBuf, succeeded: bool) -> SecurityScreenRequest {
    SecurityScreenRequest {
        succeeded,
        ..request(AuthenticationFinished, Some(state))
    }
}

fn answer(request: &SecurityScreenRequest) -> SecurityScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "securityScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &SecurityScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start(security: bool, now: i64) -> SecurityScreenPlan {
    answer(&start_request(security, now))
}

fn focused(state: &ByteBuf) -> SecurityScreenPlan {
    answer(&request(WindowFocused, Some(state)))
}

/// A lock that started closed and opened after an authentication.
fn opened(now: i64) -> ByteBuf {
    let launched = focused(&start(true, now).state);
    answer(&finished(&launched.state, true)).state
}

#[test]
fn a_new_lock_follows_the_preference() {
    let locked = start(true, T0);
    assert_eq!((locked.view, locked.effects), (LOCKED, vec![]));
    let open = start(false, T0);
    assert_eq!((open.view, open.effects), (UNLOCKED, vec![]));
}

#[test]
fn focus_starts_one_authentication_at_a_time_until_one_succeeds() {
    let first = focused(&start(true, T0).state);
    assert_eq!(first.effects, vec![LaunchAuthentication]);
    let again = focused(&first.state);
    assert!(again.effects.is_empty());
    let failed = answer(&finished(&again.state, false));
    assert_eq!((failed.view, failed.effects), (LOCKED, vec![ReportError]));
    let retry = focused(&failed.state);
    assert_eq!(retry.effects, vec![LaunchAuthentication]);
    let succeeded = answer(&finished(&retry.state, true));
    assert_eq!((succeeded.view, succeeded.effects), (UNLOCKED, vec![]));
    // A focus report that arrives after the lock opened starts nothing.
    let late = focused(&succeeded.state);
    assert_eq!((late.view, late.effects), (UNLOCKED, vec![]));
}

#[test]
fn the_lock_closes_on_resume_only_after_longer_than_the_delay() {
    let left = answer(&paused(&opened(T0), T0 + 10 * SECOND));
    assert_eq!(left.view, UNLOCKED);
    let back = answer(&resumed(&left.state, true, 1, T0 + 10 * SECOND + MINUTE));
    assert_eq!((back.view, back.effects), (UNLOCKED, vec![]));
    let left = answer(&paused(&back.state, T0 + 10 * SECOND + MINUTE));
    let late = answer(&resumed(
        &left.state,
        true,
        1,
        T0 + 10 * SECOND + 2 * MINUTE + 1,
    ));
    assert_eq!((late.view, late.effects), (LOCKED, vec![]));
}

#[test]
fn a_closed_lock_keeps_the_time_it_was_last_left_open() {
    // The lock opened at T0 is left at T0, the leave time a new lock notes.
    let opened_at_start = opened(T0);
    let locked = answer(&resumed(&opened_at_start, true, 0, T0 + 1));
    assert_eq!(locked.view, LOCKED);
    let paused_locked = answer(&paused(&locked.state, T0 + 5 * MINUTE));
    let reopened = answer(&finished(&focused(&paused_locked.state).state, true));
    let back = answer(&resumed(&reopened.state, true, 10, T0 + 10 * MINUTE + 1));
    assert_eq!(back.view, LOCKED);
}

#[test]
fn the_preference_closes_but_never_opens_the_lock() {
    let open = start(false, T0);
    let disabled = answer(&resumed(&open.state, false, 0, T0 + 1_000 * MINUTE));
    assert_eq!(disabled.view, UNLOCKED);
    let left = answer(&paused(&disabled.state, T0 + 1_000 * MINUTE));
    let enabled = answer(&resumed(&left.state, true, 0, T0 + 1_000 * MINUTE + 1));
    assert_eq!(enabled.view, LOCKED);
    let closed = start(true, T0);
    let still = answer(&resumed(&closed.state, false, 0, T0 + 1_000 * MINUTE));
    assert_eq!(still.view, LOCKED);
}

#[test]
fn elapsed_time_and_delay_are_compared_without_overflow() {
    let oldest = start(false, i64::MIN);
    // About 584 years, which is less than the longest delay of about 4,083
    // years.
    let longest = answer(&resumed(&oldest.state, true, i32::MAX, i64::MAX));
    assert_eq!(longest.view, UNLOCKED);
    let negative = answer(&resumed(&oldest.state, true, -1, i64::MIN));
    assert_eq!(negative.view, LOCKED);
    let newest = start(false, i64::MAX);
    let backwards = answer(&resumed(&newest.state, true, 0, i64::MIN));
    assert_eq!(backwards.view, UNLOCKED);
}

#[test]
fn requests_with_missing_or_extra_fields_are_rejected() {
    let invalid = RustError::Error("Invalid security screen request".to_owned());
    let state = start(true, T0).state;
    let cases = [
        SecurityScreenRequest {
            version: 2,
            ..start_request(true, T0)
        },
        SecurityScreenRequest {
            state: Some(state.clone()),
            ..start_request(true, T0)
        },
        request(Start, None),
        request(WindowFocused, None),
        request(Resumed, Some(&state)),
        SecurityScreenRequest {
            delay_minutes: None,
            ..resumed(&state, true, 0, T0)
        },
        request(Paused, Some(&state)),
        SecurityScreenRequest {
            security: true,
            ..paused(&state, T0)
        },
        SecurityScreenRequest {
            delay_minutes: Some(0),
            ..start_request(true, T0)
        },
        SecurityScreenRequest {
            now: Some(T0),
            ..request(WindowFocused, Some(&state))
        },
        SecurityScreenRequest {
            succeeded: true,
            ..request(WindowFocused, Some(&state))
        },
        SecurityScreenRequest {
            security: true,
            ..finished(&state, true)
        },
    ];
    for request in cases {
        assert_eq!(rejection(&request), invalid, "{request:?}");
    }
}

#[test]
fn malformed_states_are_rejected() {
    let bad_state = RustError::Error("Invalid security screen state".to_owned());
    let encode = |state: &SecurityState| ByteBuf::from(serde_cbor::to_vec(state).expect("encodes"));
    let authenticating_open = encode(&SecurityState {
        locked: false,
        authenticating: true,
        left_at: T0,
    });
    let consistent = encode(&SecurityState {
        locked: true,
        authenticating: true,
        left_at: T0,
    });
    assert_eq!(answer(&finished(&consistent, true)).view, UNLOCKED);
    for state in [
        ByteBuf::from(vec![0xff]),
        ByteBuf::from(vec![0xa0]),
        authenticating_open,
    ] {
        assert_eq!(rejection(&finished(&state, true)), bad_state, "{state:?}");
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
    Focused,
    Finished(bool),
    Paused(i64),
    Resumed(bool, i32, i64),
}

/// The sequences the Kotlin controller and bridge tests send, after a start
/// with the lock preference and the time.
fn chains() -> Vec<(&'static str, bool, Vec<Step>)> {
    use Step::{Finished, Focused, Paused, Resumed};
    let left = T0 + 10 * SECOND;
    vec![
        (
            "locked",
            true,
            vec![
                Focused,
                Focused,
                Finished(false),
                Focused,
                Finished(true),
                Paused(left),
                Resumed(true, 1, left + MINUTE),
                Paused(left + MINUTE),
                Resumed(true, 1, left + 2 * MINUTE + 1),
                Paused(left + 3 * MINUTE),
                Resumed(false, 0, left + 4 * MINUTE),
            ],
        ),
        (
            "disabled",
            false,
            vec![
                Resumed(false, 0, T0 + SECOND),
                Paused(T0 + 2 * SECOND),
                Resumed(true, 0, T0 + 3 * SECOND),
            ],
        ),
    ]
}

fn wire_cases() -> Vec<(String, SecurityScreenRequest)> {
    let mut cases = Vec::new();
    for (name, security, steps) in chains() {
        let first = start_request(security, T0);
        let mut state = answer(&first).state;
        cases.push((format!("{name}0"), first));
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Focused => request(WindowFocused, Some(&state)),
                Step::Finished(succeeded) => finished(&state, succeeded),
                Step::Paused(now) => paused(&state, now),
                Step::Resumed(security, delay, now) => resumed(&state, security, delay, now),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        SecurityScreenRequest {
            version: 2,
            ..start_request(true, T0)
        },
    ));
    cases.push((
        "badState".to_owned(),
        request(WindowFocused, Some(&ByteBuf::from(vec![0xff]))),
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
            serde_cbor::from_slice::<SecurityScreenRequest>(&request_cbor).expect("decodes"),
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
    let committed = include_str!("../../../test_data/security_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
