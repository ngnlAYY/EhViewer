use super::{
    FollowUpRequest, FollowUpStep, SignInFlowKind, SignInFlowPlan, SignInFlowRequest,
    build_envelope,
};
use crate::contracts::RustError;
use crate::session::GallerySite;
use std::fmt::Write as _;

fn request(kind: SignInFlowKind) -> SignInFlowRequest {
    SignInFlowRequest {
        version: 1,
        kind,
        username: None,
        profile_name: None,
        probe_succeeded: false,
        finished: false,
        completion_in_flight: false,
        cloudflare_bypassed: false,
        signed_in: false,
        http_status: None,
    }
}

fn plan(request: &SignInFlowRequest) -> SignInFlowPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "signInFlow")
    );
    let plan = envelope.payload.expect("a plan");
    assert_eq!(plan.kind, request.kind);
    plan
}

#[test]
fn the_follow_up_reads_the_profile_news_and_both_settings_pages() {
    let plan = plan(&request(SignInFlowKind::FollowUp));
    let step = |request, site, flush_cookies, probe| FollowUpStep {
        request,
        site,
        flush_cookies,
        probe,
    };
    assert_eq!(
        plan.steps,
        vec![
            step(FollowUpRequest::Profile, None, false, false),
            step(FollowUpRequest::News, None, false, false),
            step(
                FollowUpRequest::UserConfig,
                Some(GallerySite::Public),
                true,
                false
            ),
            step(
                FollowUpRequest::UserConfig,
                Some(GallerySite::ExHentai),
                true,
                true
            ),
        ]
    );
    assert_eq!(plan.steps.iter().filter(|step| step.probe).count(), 1);
    assert_eq!(
        (
            plan.username,
            plan.site,
            plan.complete,
            plan.refresh_profile
        ),
        (None, None, false, false)
    );
}

#[test]
fn the_profile_name_wins_and_the_probe_picks_the_site() {
    let authentication = |username: Option<&str>, profile_name: Option<&str>, probe_succeeded| {
        plan(&SignInFlowRequest {
            username: username.map(str::to_owned),
            profile_name: profile_name.map(str::to_owned),
            probe_succeeded,
            ..request(SignInFlowKind::Authentication)
        })
    };
    let committed = authentication(Some("identity"), Some("profile"), true);
    assert_eq!(
        (committed.username, committed.site),
        (Some("profile".to_owned()), Some(GallerySite::ExHentai))
    );
    let password = authentication(Some("identity"), None, false);
    assert_eq!(
        (password.username, password.site),
        (Some("identity".to_owned()), Some(GallerySite::Public))
    );
    let web_view = authentication(None, Some(""), false);
    assert_eq!(web_view.username, Some(String::new()));
    let anonymous = authentication(None, None, true);
    assert_eq!(
        (anonymous.username, anonymous.site),
        (None, Some(GallerySite::ExHentai))
    );
    assert!(anonymous.steps.is_empty());
}

#[test]
fn a_finished_page_completes_once_it_has_the_identity_cookies() {
    let page = |finished, completion_in_flight, cloudflare_bypassed, signed_in| {
        let plan = plan(&SignInFlowRequest {
            finished,
            completion_in_flight,
            cloudflare_bypassed,
            signed_in,
            ..request(SignInFlowKind::WebViewPage)
        });
        (plan.disable_desktop_site, plan.complete)
    };
    assert_eq!(page(true, false, false, false), (false, false));
    assert_eq!(page(true, false, true, false), (true, false));
    assert_eq!(page(true, false, false, true), (false, true));
    assert_eq!(page(true, false, true, true), (true, true));
    for (completion_in_flight, finished) in [(false, false), (true, true), (true, false)] {
        assert_eq!(
            page(finished, completion_in_flight, true, true),
            (false, false)
        );
    }
}

#[test]
fn only_a_missing_avatar_refreshes_the_profile() {
    let failure = |http_status| {
        plan(&SignInFlowRequest {
            http_status,
            ..request(SignInFlowKind::AvatarFailure)
        })
        .refresh_profile
    };
    assert!(failure(Some(404)));
    for http_status in [None, Some(200), Some(403), Some(410), Some(500)] {
        assert!(!failure(http_status));
    }
}

#[test]
fn other_versions_are_refused() {
    let envelope = build_envelope(&SignInFlowRequest {
        version: 2,
        ..request(SignInFlowKind::FollowUp)
    });
    assert_eq!(envelope.payload, None);
    assert_eq!(
        envelope.error,
        Some(RustError::Error("Invalid sign-in flow request".to_owned()))
    );
}

#[test]
fn missing_facts_decode_as_absent() {
    let mut bytes = Vec::new();
    // {"version": 1, "kind": "webViewPage"}
    bytes.extend_from_slice(&[0xa2, 0x67]);
    bytes.extend_from_slice(b"version");
    bytes.extend_from_slice(&[0x01, 0x64]);
    bytes.extend_from_slice(b"kind");
    bytes.push(0x6b);
    bytes.extend_from_slice(b"webViewPage");
    let decoded: SignInFlowRequest = serde_cbor::from_slice(&bytes).expect("decodes");
    assert_eq!(decoded, request(SignInFlowKind::WebViewPage));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin tests send, by name. The Kotlin fake native call
/// answers each with this table's response, so both sides encode alike.
fn wire_cases() -> Vec<(&'static str, SignInFlowRequest)> {
    let authentication =
        |username: Option<&str>, profile_name: Option<&str>, probe_succeeded| SignInFlowRequest {
            username: username.map(str::to_owned),
            profile_name: profile_name.map(str::to_owned),
            probe_succeeded,
            ..request(SignInFlowKind::Authentication)
        };
    let page = |finished, completion_in_flight, cloudflare_bypassed, signed_in| SignInFlowRequest {
        finished,
        completion_in_flight,
        cloudflare_bypassed,
        signed_in,
        ..request(SignInFlowKind::WebViewPage)
    };
    let avatar = |http_status| SignInFlowRequest {
        http_status,
        ..request(SignInFlowKind::AvatarFailure)
    };
    vec![
        ("followUp", request(SignInFlowKind::FollowUp)),
        (
            "authentication",
            authentication(Some("identity"), Some("profile"), true),
        ),
        (
            "authenticationPassword",
            authentication(Some("identity"), None, false),
        ),
        (
            "authenticationWebView",
            authentication(None, Some("profile"), false),
        ),
        ("authenticationNone", authentication(None, None, false)),
        ("pageLoading", page(false, false, true, true)),
        ("pageFinished", page(true, false, false, false)),
        ("pageBypassed", page(true, false, true, false)),
        ("pageSignedIn", page(true, false, false, true)),
        ("pageBoth", page(true, false, true, true)),
        ("pageInFlight", page(true, true, true, true)),
        ("avatarMissing", avatar(Some(404))),
        ("avatarServer", avatar(Some(500))),
        ("avatarOther", avatar(None)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<SignInFlowRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/sign_in_flow_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
