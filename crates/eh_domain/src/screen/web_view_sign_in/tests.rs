use super::{
    SignInOutcome, WebViewSignInScreenAction, WebViewSignInScreenEffect, WebViewSignInScreenPlan,
    WebViewSignInScreenRequest, WebViewSignInScreenView, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use SignInOutcome::{Cancelled, Committed, Failed, Superseded};
use WebViewSignInScreenAction::{AttemptBegun, Launched, PageChanged, SignInFinished, Start};
use WebViewSignInScreenEffect::{
    BeginSignIn, CompleteSignIn, DestroyWebView, DisableDesktopSite, PopBack, WatchPages,
};

const HIDDEN: WebViewSignInScreenView = WebViewSignInScreenView {
    show_web_view: false,
};
const SHOWN: WebViewSignInScreenView = WebViewSignInScreenView {
    show_web_view: true,
};

/// A page's facts: whether it stopped loading, and whether the cookie store
/// holds a Cloudflare clearance and the identity cookies.
type Page = (bool, bool, bool);

fn request(
    action: WebViewSignInScreenAction,
    state: Option<&ByteBuf>,
) -> WebViewSignInScreenRequest {
    WebViewSignInScreenRequest {
        version: 1,
        state: state.cloned(),
        action,
        finished: false,
        cloudflare_bypassed: false,
        signed_in: false,
        outcome: None,
    }
}

fn page(
    state: &ByteBuf,
    (finished, cloudflare_bypassed, signed_in): Page,
) -> WebViewSignInScreenRequest {
    WebViewSignInScreenRequest {
        finished,
        cloudflare_bypassed,
        signed_in,
        ..request(PageChanged, Some(state))
    }
}

fn finished(state: &ByteBuf, outcome: SignInOutcome) -> WebViewSignInScreenRequest {
    WebViewSignInScreenRequest {
        outcome: Some(outcome),
        ..request(SignInFinished, Some(state))
    }
}

fn answer(request: &WebViewSignInScreenRequest) -> WebViewSignInScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "webViewSignInScreen")
    );
    envelope.payload.expect("a plan")
}

fn rejection(request: &WebViewSignInScreenRequest) -> RustError {
    let envelope = build_envelope(request);
    assert!(envelope.payload.is_none());
    envelope.error.expect("an error")
}

fn start() -> WebViewSignInScreenPlan {
    answer(&request(Start, None))
}

/// The state once the attempt began and the pages are watched.
fn watching() -> ByteBuf {
    let launched = answer(&request(Launched, Some(&start().state)));
    answer(&request(AttemptBegun, Some(&launched.state))).state
}

/// The state once a signed-in page started the completion.
fn completing() -> ByteBuf {
    answer(&page(&watching(), (true, false, true))).state
}

#[test]
fn the_web_view_shows_once_the_attempt_began() {
    let fresh = start();
    assert_eq!((fresh.view, fresh.effects), (HIDDEN, vec![]));
    let launched = answer(&request(Launched, Some(&fresh.state)));
    assert_eq!(
        (launched.view, launched.effects),
        (HIDDEN, vec![BeginSignIn])
    );
    let begun = answer(&request(AttemptBegun, Some(&launched.state)));
    assert_eq!((begun.view, begun.effects), (SHOWN, vec![WatchPages]));
}

#[test]
fn a_finished_page_acts_on_the_cookie_store_once() {
    let state = watching();
    let effects = |facts| answer(&page(&state, facts)).effects;
    assert!(effects((false, true, true)).is_empty());
    assert!(effects((true, false, false)).is_empty());
    assert_eq!(effects((true, true, false)), vec![DisableDesktopSite]);
    assert_eq!(effects((true, false, true)), vec![CompleteSignIn]);
    assert_eq!(
        effects((true, true, true)),
        vec![DisableDesktopSite, CompleteSignIn]
    );
    // While the completion runs, and after it ended, pages do nothing.
    let in_flight = completing();
    assert!(
        answer(&page(&in_flight, (true, true, true)))
            .effects
            .is_empty()
    );
    let done = answer(&finished(&in_flight, Committed)).state;
    let later = answer(&page(&done, (true, true, true)));
    assert_eq!((later.view, later.effects), (SHOWN, vec![]));
}

#[test]
fn only_a_committed_sign_in_stays_on_the_screen() {
    let outcome = |outcome| answer(&finished(&completing(), outcome)).effects;
    assert_eq!(outcome(Committed), vec![DestroyWebView]);
    assert_eq!(outcome(Superseded), vec![DestroyWebView, PopBack]);
    assert_eq!(outcome(Failed), vec![DestroyWebView, PopBack]);
    assert!(outcome(Cancelled).is_empty());
}

#[test]
fn actions_out_of_their_phase_change_nothing() {
    let fresh = start().state;
    let launched = answer(&request(Launched, Some(&fresh))).state;
    let cases = [
        request(AttemptBegun, Some(&fresh)),
        page(&fresh, (true, true, true)),
        finished(&fresh, Committed),
        request(Launched, Some(&launched)),
        page(&launched, (true, true, true)),
        request(Launched, Some(&watching())),
        request(AttemptBegun, Some(&watching())),
        finished(&watching(), Committed),
        request(AttemptBegun, Some(&completing())),
    ];
    for request in cases {
        let unchanged = answer(&request);
        assert!(unchanged.effects.is_empty(), "{request:?}");
        assert_eq!(
            Some(&unchanged.state),
            request.state.as_ref(),
            "{request:?}"
        );
    }
}

#[test]
fn malformed_requests_and_states_are_rejected() {
    let invalid = RustError::Error("Invalid WebView sign-in screen request".to_owned());
    let bad_state = RustError::Error("Invalid WebView sign-in screen state".to_owned());
    let state = watching();
    let cases = [
        (
            WebViewSignInScreenRequest {
                version: 2,
                ..request(Start, None)
            },
            &invalid,
        ),
        (request(Start, Some(&state)), &invalid),
        (request(Launched, None), &invalid),
        (request(SignInFinished, Some(&state)), &invalid),
        (
            WebViewSignInScreenRequest {
                outcome: Some(Committed),
                ..page(&state, (true, false, true))
            },
            &invalid,
        ),
        (
            WebViewSignInScreenRequest {
                finished: true,
                ..request(Launched, Some(&state))
            },
            &invalid,
        ),
        (
            WebViewSignInScreenRequest {
                signed_in: true,
                ..finished(&state, Failed)
            },
            &invalid,
        ),
        (
            request(Launched, Some(&ByteBuf::from(vec![0xff]))),
            &bad_state,
        ),
        (
            request(Launched, Some(&ByteBuf::from(vec![0xa0]))),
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
    Do(WebViewSignInScreenAction),
    Page(Page),
    Finished(SignInOutcome),
}

/// The sequences the Kotlin controller tests send.
fn chains() -> Vec<(&'static str, Vec<Step>)> {
    use Step::{Do, Finished, Page};
    let begin = [Do(Launched), Do(AttemptBegun)];
    let chain = |steps: &[Step]| [begin.as_slice(), steps].concat();
    vec![
        (
            "committed",
            chain(&[
                Page((false, true, true)),
                Page((true, true, false)),
                Page((false, true, false)),
                Page((true, false, true)),
                Finished(Committed),
                Page((true, true, true)),
            ]),
        ),
        (
            "superseded",
            chain(&[Page((true, true, true)), Finished(Superseded)]),
        ),
        (
            "failed",
            chain(&[Page((true, false, true)), Finished(Failed)]),
        ),
        (
            "cancelled",
            chain(&[Page((true, false, true)), Finished(Cancelled)]),
        ),
    ]
}

/// The page facts the original's decision was compared on, each sent to a
/// screen that watches its pages.
const PARITY_PAGES: [Page; 5] = [
    (false, true, true),
    (true, false, false),
    (true, true, false),
    (true, false, true),
    (true, true, true),
];

fn wire_cases() -> Vec<(String, WebViewSignInScreenRequest)> {
    let mut cases = vec![("start".to_owned(), request(Start, None))];
    let fresh = start().state;
    for (name, steps) in chains() {
        let mut state = fresh.clone();
        for (index, step) in steps.into_iter().enumerate() {
            let next = match step {
                Step::Do(action) => request(action, Some(&state)),
                Step::Page(facts) => page(&state, facts),
                Step::Finished(outcome) => finished(&state, outcome),
            };
            state = answer(&next).state;
            cases.push((format!("{name}{}", index + 1), next));
        }
    }
    let state = watching();
    for (index, facts) in PARITY_PAGES.into_iter().enumerate() {
        cases.push((format!("parity{}", index + 1), page(&state, facts)));
    }
    cases.push((
        "parityInFlight".to_owned(),
        page(&completing(), (true, true, true)),
    ));
    cases.push((
        "badVersion".to_owned(),
        WebViewSignInScreenRequest {
            version: 2,
            ..request(Start, None)
        },
    ));
    cases.push((
        "badState".to_owned(),
        request(Launched, Some(&ByteBuf::from(vec![0xff]))),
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
            serde_cbor::from_slice::<WebViewSignInScreenRequest>(&request_cbor).expect("decodes"),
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
    let committed = include_str!("../../../test_data/web_view_sign_in_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
