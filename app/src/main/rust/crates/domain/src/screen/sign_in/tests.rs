use super::{
    SignInPasswordIcon, SignInScreenAction, SignInScreenEffect, SignInScreenEffectKind,
    SignInScreenOutcome, SignInScreenPlan, SignInScreenRequest, SignInScreenView, StoredJob,
    StoredPhase, StoredState, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use SignInScreenAction::{
    EnterGuest, FailureDialogCompleted, GuestCompleted, OpenRegistration, OpenWebView, Restore,
    SignInCompleted, Start, Submit, TogglePasswordVisibility,
};
use SignInScreenEffectKind::{
    ClearFocus, NavigateWebViewSignIn, RequestGuest, RequestPasswordSignIn,
    SetProgressIndicatorVisible, ShowSignInFailure,
};

fn request(action: SignInScreenAction, state: Option<&ByteBuf>) -> SignInScreenRequest {
    SignInScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        username_empty: false,
        password_empty: false,
        job: None,
        outcome: None,
    }
}

fn submit(state: &ByteBuf, username_empty: bool, password_empty: bool) -> SignInScreenRequest {
    SignInScreenRequest {
        username_empty,
        password_empty,
        ..request(Submit, Some(state))
    }
}

fn completed(state: &ByteBuf, job: u64, outcome: SignInScreenOutcome) -> SignInScreenRequest {
    SignInScreenRequest {
        job: Some(job),
        outcome: Some(outcome),
        ..request(SignInCompleted, Some(state))
    }
}

fn ended(action: SignInScreenAction, state: &ByteBuf, job: u64) -> SignInScreenRequest {
    SignInScreenRequest {
        job: Some(job),
        ..request(action, Some(state))
    }
}

fn answer(request: &SignInScreenRequest) -> SignInScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "signInScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &SignInScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start() -> SignInScreenPlan {
    answer(&request(Start, None))
}

const fn effect(kind: SignInScreenEffectKind) -> SignInScreenEffect {
    SignInScreenEffect {
        kind,
        visible: None,
        job: None,
    }
}

const fn with_job(kind: SignInScreenEffectKind, job: u64) -> SignInScreenEffect {
    SignInScreenEffect {
        kind,
        visible: None,
        job: Some(job),
    }
}

const fn spinner(visible: bool) -> SignInScreenEffect {
    SignInScreenEffect {
        kind: SetProgressIndicatorVisible,
        visible: Some(visible),
        job: None,
    }
}

const FRESH: SignInScreenView = SignInScreenView {
    show_username_error: false,
    show_password_error: false,
    password_hidden: true,
    progress_indicator_visible: false,
    busy: false,
    password_icon: SignInPasswordIcon::Visibility,
};

#[test]
fn a_new_screen_has_no_errors_or_spinner_and_hides_the_password() {
    let plan = start();
    assert_eq!(plan.view, FRESH);
    assert!(plan.effects.is_empty());
    let again = answer(&request(Restore, Some(&plan.state)));
    assert_eq!((again.view, again.state), (FRESH, plan.state));
}

#[test]
fn errors_follow_the_original_order_and_stay_until_the_next_submission() {
    let fresh = start().state;
    let username = answer(&submit(&fresh, true, true));
    assert_eq!(
        username.view,
        SignInScreenView {
            show_username_error: true,
            ..FRESH
        }
    );
    assert!(username.effects.is_empty());
    let password = answer(&submit(&username.state, false, true));
    assert_eq!(
        password.view,
        SignInScreenView {
            show_password_error: true,
            password_icon: SignInPasswordIcon::ErrorInfo,
            ..FRESH
        }
    );
    let sticky = answer(&submit(&password.state, true, true));
    assert_eq!(
        sticky.view,
        SignInScreenView {
            show_username_error: true,
            show_password_error: true,
            password_icon: SignInPasswordIcon::ErrorInfo,
            ..FRESH
        }
    );
    let toggled = answer(&request(TogglePasswordVisibility, Some(&sticky.state)));
    assert_eq!(toggled.view, sticky.view);
}

#[test]
fn the_visibility_button_switches_the_icon_and_the_obfuscation() {
    let shown = answer(&request(TogglePasswordVisibility, Some(&start().state)));
    assert_eq!(
        shown.view,
        SignInScreenView {
            password_hidden: false,
            password_icon: SignInPasswordIcon::VisibilityOff,
            ..FRESH
        }
    );
    let hidden = answer(&request(TogglePasswordVisibility, Some(&shown.state)));
    assert_eq!(hidden.view, FRESH);
}

#[test]
fn a_password_sign_in_clears_focus_shows_the_spinner_and_blocks_another() {
    let running = answer(&submit(&start().state, false, false));
    assert_eq!(
        running.effects,
        vec![
            effect(ClearFocus),
            spinner(true),
            with_job(RequestPasswordSignIn, 1)
        ]
    );
    assert!(running.view.busy && running.view.progress_indicator_visible);
    for blocked in [
        submit(&running.state, false, false),
        request(EnterGuest, Some(&running.state)),
    ] {
        let plan = answer(&blocked);
        assert!(plan.effects.is_empty());
        assert_eq!(plan.state, running.state);
    }
    let links = answer(&request(OpenRegistration, Some(&running.state)));
    assert_eq!(
        links.effects,
        vec![effect(SignInScreenEffectKind::OpenRegistration)]
    );

    let accepted = answer(&completed(&running.state, 1, SignInScreenOutcome::Accepted));
    assert!(accepted.effects.is_empty());
    assert!(!accepted.view.busy && accepted.view.progress_indicator_visible);
    let cancelled = answer(&completed(
        &running.state,
        1,
        SignInScreenOutcome::Cancelled,
    ));
    assert_eq!(cancelled.view, accepted.view);
    let obsolete = answer(&completed(&running.state, 1, SignInScreenOutcome::Obsolete));
    assert_eq!(obsolete.effects, vec![spinner(false)]);
    assert_eq!(obsolete.view, FRESH);
    let late = answer(&completed(&running.state, 2, SignInScreenOutcome::Accepted));
    assert!(late.effects.is_empty());
    assert_eq!(late.state, running.state);
}

#[test]
fn a_failed_sign_in_stays_busy_until_its_dialog_closes() {
    let running = answer(&submit(&start().state, false, false));
    let failed = answer(&completed(&running.state, 1, SignInScreenOutcome::Failed));
    assert_eq!(
        failed.effects,
        vec![
            effect(ClearFocus),
            spinner(false),
            with_job(ShowSignInFailure, 1)
        ]
    );
    assert!(failed.view.busy && !failed.view.progress_indicator_visible);
    assert!(
        answer(&submit(&failed.state, false, false))
            .effects
            .is_empty()
    );
    let wrong = answer(&ended(GuestCompleted, &failed.state, 1));
    assert!(wrong.view.busy);
    let closed = answer(&ended(FailureDialogCompleted, &failed.state, 1));
    assert_eq!(closed.view, FRESH);
    let again = answer(&submit(&closed.state, false, false));
    assert_eq!(again.effects[2], with_job(RequestPasswordSignIn, 2));
}

#[test]
fn guest_mode_is_busy_until_its_request_ends_and_keeps_the_spinner_hidden() {
    let guest = answer(&request(EnterGuest, Some(&start().state)));
    assert_eq!(guest.effects, vec![with_job(RequestGuest, 1)]);
    assert_eq!(
        guest.view,
        SignInScreenView {
            busy: true,
            ..FRESH
        }
    );
    let dialog = answer(&ended(FailureDialogCompleted, &guest.state, 1));
    assert!(dialog.view.busy);
    let done = answer(&ended(GuestCompleted, &guest.state, 1));
    assert_eq!(done.view, FRESH);
}

#[test]
fn the_links_open_without_changing_the_state() {
    let fresh = start().state;
    let register = answer(&request(OpenRegistration, Some(&fresh)));
    assert_eq!(
        register.effects,
        vec![effect(SignInScreenEffectKind::OpenRegistration)]
    );
    let web_view = answer(&request(OpenWebView, Some(&fresh)));
    assert_eq!(web_view.effects, vec![effect(NavigateWebViewSignIn)]);
    assert_eq!((register.state, web_view.state), (fresh.clone(), fresh));
}

#[test]
fn a_recreated_screen_keeps_the_spinner_but_not_the_job() {
    let running = answer(&submit(&start().state, false, false));
    let restored = answer(&request(Restore, Some(&running.state)));
    assert!(restored.effects.is_empty());
    assert_eq!(
        restored.view,
        SignInScreenView {
            progress_indicator_visible: true,
            ..FRESH
        }
    );
    let stale = answer(&completed(
        &restored.state,
        1,
        SignInScreenOutcome::Obsolete,
    ));
    assert!(stale.effects.is_empty());
    let next = answer(&submit(&restored.state, false, false));
    assert_eq!(next.effects[2], with_job(RequestPasswordSignIn, 2));
}

fn stored(job: Option<StoredJob>, last_job_id: u64) -> ByteBuf {
    ByteBuf::from(
        serde_cbor::to_vec(&StoredState {
            show_username_error: false,
            show_password_error: false,
            password_hidden: true,
            progress_indicator_visible: true,
            job,
            last_job_id,
        })
        .expect("encodes"),
    )
}

#[test]
fn stored_jobs_of_every_phase_round_trip() {
    for (phase, kind) in [
        (StoredPhase::Password, SignInCompleted),
        (StoredPhase::FailureDialog, FailureDialogCompleted),
        (StoredPhase::Guest, GuestCompleted),
    ] {
        let state = stored(Some(StoredJob { phase, id: 2 }), 2);
        let busy = answer(&request(OpenWebView, Some(&state)));
        assert_eq!(busy.state, state);
        assert!(busy.view.busy);
        let mut done = ended(kind, &state, 2);
        if kind == SignInCompleted {
            done.outcome = Some(SignInScreenOutcome::Accepted);
        }
        assert!(!answer(&done).view.busy);
    }
}

#[test]
fn malformed_requests_and_states_are_rejected() {
    let invalid = RustError::Error("Invalid sign-in screen request".to_owned());
    let bad_state = RustError::Error("Invalid sign-in screen state".to_owned());
    let fresh = start().state;
    let cases = [
        (
            SignInScreenRequest {
                version: 2,
                ..request(Start, None)
            },
            &invalid,
        ),
        (request(Start, Some(&fresh)), &invalid),
        (request(Submit, None), &invalid),
        (request(Restore, None), &invalid),
        (request(SignInCompleted, Some(&fresh)), &invalid),
        (
            SignInScreenRequest {
                job: Some(1),
                ..request(SignInCompleted, Some(&fresh))
            },
            &invalid,
        ),
        (request(GuestCompleted, Some(&fresh)), &invalid),
        (
            SignInScreenRequest {
                username_empty: true,
                ..request(TogglePasswordVisibility, Some(&fresh))
            },
            &invalid,
        ),
        (
            SignInScreenRequest {
                password_empty: true,
                ..request(Start, None)
            },
            &invalid,
        ),
        (
            SignInScreenRequest {
                job: Some(1),
                ..submit(&fresh, false, false)
            },
            &invalid,
        ),
        (
            SignInScreenRequest {
                outcome: Some(SignInScreenOutcome::Failed),
                ..ended(GuestCompleted, &fresh, 1)
            },
            &invalid,
        ),
        (
            request(OpenWebView, Some(&ByteBuf::from(vec![0xff]))),
            &bad_state,
        ),
        (
            request(
                OpenWebView,
                Some(&stored(
                    Some(StoredJob {
                        phase: StoredPhase::Guest,
                        id: 3,
                    }),
                    2,
                )),
            ),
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
    Submit(bool, bool),
    Do(SignInScreenAction),
    Completed(u64, SignInScreenOutcome),
    Ended(SignInScreenAction, u64),
}

/// The sequences the Kotlin screen, controller and bridge tests send.
fn chains() -> Vec<(&'static str, Vec<Step>)> {
    use SignInScreenOutcome::{Accepted, Cancelled, Failed, Obsolete};
    use Step::{Completed, Do, Ended};
    let sign_in = Step::Submit(false, false);
    vec![
        (
            "errors",
            vec![
                Step::Submit(true, true),
                Step::Submit(false, true),
                Step::Submit(true, true),
            ],
        ),
        ("passwordError", vec![Step::Submit(false, true)]),
        (
            "toggle",
            vec![Do(TogglePasswordVisibility), Do(TogglePasswordVisibility)],
        ),
        ("accepted", vec![sign_in, Completed(1, Accepted)]),
        ("busy", vec![sign_in, sign_in, Do(EnterGuest)]),
        ("obsolete", vec![sign_in, Completed(1, Obsolete)]),
        ("cancelled", vec![sign_in, Completed(1, Cancelled)]),
        (
            "failed",
            vec![
                sign_in,
                Completed(1, Failed),
                Ended(FailureDialogCompleted, 1),
                sign_in,
            ],
        ),
        ("guest", vec![Do(EnterGuest), Ended(GuestCompleted, 1)]),
        ("links", vec![Do(OpenRegistration), Do(OpenWebView)]),
        ("restore", vec![sign_in, Do(Restore)]),
    ]
}

fn wire_cases() -> Vec<(String, SignInScreenRequest)> {
    let mut cases = vec![("start".to_owned(), request(Start, None))];
    let fresh = start().state;
    for (name, steps) in chains() {
        let mut state = fresh.clone();
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Submit(username_empty, password_empty) => {
                    submit(&state, username_empty, password_empty)
                }
                Step::Do(action) => request(action, Some(&state)),
                Step::Completed(job, outcome) => completed(&state, job, outcome),
                Step::Ended(action, job) => ended(action, &state, job),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    cases.push((
        "badVersion".to_owned(),
        SignInScreenRequest {
            version: 2,
            ..request(Start, None)
        },
    ));
    cases.push((
        "badState".to_owned(),
        request(OpenWebView, Some(&ByteBuf::from(vec![0xff]))),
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
            serde_cbor::from_slice::<SignInScreenRequest>(&request_cbor).expect("decodes"),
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
    let committed = include_str!("../../../test_data/sign_in_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
