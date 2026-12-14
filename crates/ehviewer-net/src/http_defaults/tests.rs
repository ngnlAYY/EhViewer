use super::{
    ACCEPT, ACCEPT_LANGUAGE, CLIENT_TIMEOUTS, HeaderEdit, HeaderOp, HttpDefaultsKind,
    HttpDefaultsPlan, HttpDefaultsRequest, TRANSFER_TIMEOUTS, Timeouts, build_envelope,
    chrome_major, request_edits, user_agent,
};
use ehviewer_domain::contracts::RustError;
use std::fmt::Write as _;

const WEB_VIEW: &str = "131.0.6778.135";
const MOBILE: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
const DESKTOP: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn edit(op: HeaderOp, name: &str, values: &[&str]) -> HeaderEdit {
    HeaderEdit {
        op,
        name: name.to_owned(),
        values: values.iter().map(|&value| value.to_owned()).collect(),
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

#[test]
fn the_major_version_is_the_text_before_the_first_dot() {
    assert_eq!(chrome_major(WEB_VIEW), "131");
    assert_eq!(chrome_major("131"), "131");
    assert_eq!(chrome_major(".5"), "");
    assert_eq!(chrome_major(""), "");
}

#[test]
fn user_agents_are_chromes_for_the_webview_major() {
    assert_eq!(user_agent(WEB_VIEW, false), MOBILE);
    assert_eq!(user_agent(WEB_VIEW, true), DESKTOP);
    assert_eq!(
        user_agent("unknown", false),
        "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/unknown.0.0.0 Mobile Safari/537.36"
    );
}

#[test]
fn requests_get_accept_language_and_the_user_agent() {
    assert_eq!(
        request_edits(WEB_VIEW, false, false, None),
        vec![
            edit(HeaderOp::Append, "Accept", &[ACCEPT]),
            edit(HeaderOp::Append, "Accept-Language", &[ACCEPT_LANGUAGE]),
            edit(HeaderOp::Set, "User-Agent", &[MOBILE]),
        ]
    );
    assert_eq!(
        request_edits(WEB_VIEW, true, true, None),
        vec![
            edit(HeaderOp::Append, "Accept-Language", &[ACCEPT_LANGUAGE]),
            edit(HeaderOp::Set, "User-Agent", &[DESKTOP]),
        ]
    );
}

#[test]
fn a_requests_own_accept_language_comes_first_and_moves_to_the_end() {
    assert_eq!(
        request_edits(WEB_VIEW, false, true, Some(&strings(&["fr", "fr"]))),
        vec![
            edit(
                HeaderOp::Replace,
                "Accept-Language",
                &["fr", "fr", ACCEPT_LANGUAGE]
            ),
            edit(HeaderOp::Set, "User-Agent", &[MOBILE]),
        ]
    );
    assert_eq!(
        request_edits(
            WEB_VIEW,
            false,
            true,
            Some(&strings(&[ACCEPT_LANGUAGE, "fr"]))
        )[0],
        edit(
            HeaderOp::Replace,
            "Accept-Language",
            &[ACCEPT_LANGUAGE, "fr"]
        )
    );
    assert_eq!(
        request_edits(WEB_VIEW, false, true, Some(&[]))[0],
        edit(HeaderOp::Replace, "Accept-Language", &[ACCEPT_LANGUAGE])
    );
}

#[test]
fn timeouts_bound_the_exchange_but_not_a_transfer() {
    assert_eq!(
        CLIENT_TIMEOUTS,
        Timeouts {
            request_millis: Some(10_000),
            ..Timeouts::default()
        }
    );
    assert_eq!(TRANSFER_TIMEOUTS, Timeouts::default());
}

fn request(kind: HttpDefaultsKind) -> HttpDefaultsRequest {
    HttpDefaultsRequest {
        version: 1,
        kind,
        web_view_version: None,
        desktop_site: false,
        has_accept: false,
        accept_language: None,
    }
}

fn with_web_view(kind: HttpDefaultsKind) -> HttpDefaultsRequest {
    HttpDefaultsRequest {
        web_view_version: Some(WEB_VIEW.to_owned()),
        ..request(kind)
    }
}

fn plan(request: &HttpDefaultsRequest) -> HttpDefaultsPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "httpDefaults")
    );
    envelope.payload.expect("a plan")
}

#[test]
fn every_operation_runs_through_the_envelope() {
    let empty = |kind| HttpDefaultsPlan {
        kind,
        edits: Vec::new(),
        user_agent: None,
        timeouts: None,
    };
    assert_eq!(
        plan(&HttpDefaultsRequest {
            desktop_site: true,
            accept_language: Some(strings(&["fr"])),
            ..with_web_view(HttpDefaultsKind::Request)
        }),
        HttpDefaultsPlan {
            edits: request_edits(WEB_VIEW, true, false, Some(&strings(&["fr"]))),
            ..empty(HttpDefaultsKind::Request)
        }
    );
    assert_eq!(
        plan(&with_web_view(HttpDefaultsKind::WebView)),
        HttpDefaultsPlan {
            user_agent: Some(MOBILE.to_owned()),
            ..empty(HttpDefaultsKind::WebView)
        }
    );
    assert_eq!(
        plan(&request(HttpDefaultsKind::Client)),
        HttpDefaultsPlan {
            timeouts: Some(CLIENT_TIMEOUTS),
            ..empty(HttpDefaultsKind::Client)
        }
    );
    assert_eq!(
        plan(&request(HttpDefaultsKind::Transfer)),
        HttpDefaultsPlan {
            timeouts: Some(TRANSFER_TIMEOUTS),
            ..empty(HttpDefaultsKind::Transfer)
        }
    );
}

#[test]
fn invalid_requests_are_refused() {
    for request in [
        HttpDefaultsRequest {
            version: 2,
            ..request(HttpDefaultsKind::Client)
        },
        request(HttpDefaultsKind::Request),
        request(HttpDefaultsKind::WebView),
    ] {
        let envelope = build_envelope(&request);
        assert_eq!(envelope.payload, None);
        assert_eq!(
            envelope.error,
            Some(RustError::Error("Invalid HTTP defaults request".to_owned()))
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin tests send, by name. The Kotlin fake native call
/// answers each with this table's response, so both sides encode alike.
fn wire_cases() -> Vec<(&'static str, HttpDefaultsRequest)> {
    vec![
        ("mobile", with_web_view(HttpDefaultsKind::Request)),
        (
            "desktop",
            HttpDefaultsRequest {
                desktop_site: true,
                ..with_web_view(HttpDefaultsKind::Request)
            },
        ),
        (
            "accept",
            HttpDefaultsRequest {
                has_accept: true,
                ..with_web_view(HttpDefaultsKind::Request)
            },
        ),
        (
            "language",
            HttpDefaultsRequest {
                accept_language: Some(strings(&["fr-FR"])),
                ..with_web_view(HttpDefaultsKind::Request)
            },
        ),
        (
            "languageDefault",
            HttpDefaultsRequest {
                accept_language: Some(strings(&[ACCEPT_LANGUAGE])),
                ..with_web_view(HttpDefaultsKind::Request)
            },
        ),
        (
            "languageEmpty",
            HttpDefaultsRequest {
                accept_language: Some(Vec::new()),
                ..with_web_view(HttpDefaultsKind::Request)
            },
        ),
        ("webView", with_web_view(HttpDefaultsKind::WebView)),
        ("client", request(HttpDefaultsKind::Client)),
        ("transfer", request(HttpDefaultsKind::Transfer)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<HttpDefaultsRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../test_data/http_defaults_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
