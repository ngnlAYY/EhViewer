use super::{
    PrivacyScreenAction, PrivacyScreenEffect, PrivacyScreenPlan, PrivacyScreenRequest,
    build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use PrivacyScreenAction::{ClearConfirmed, ClearTapped};
use PrivacyScreenEffect::{ClearHistory, ConfirmClear, ShowCleared};

fn request(action: PrivacyScreenAction) -> PrivacyScreenRequest {
    PrivacyScreenRequest { version: 1, action }
}

fn answer(request: &PrivacyScreenRequest) -> PrivacyScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "privacyScreen")
    );
    envelope.payload.expect("a plan")
}

#[test]
fn clearing_asks_then_clears_and_says_so() {
    assert_eq!(answer(&request(ClearTapped)).effects, vec![ConfirmClear]);
    assert_eq!(
        answer(&request(ClearConfirmed)).effects,
        vec![ClearHistory, ShowCleared]
    );
}

#[test]
fn another_version_is_rejected() {
    let envelope = build_envelope(&PrivacyScreenRequest {
        version: 2,
        ..request(ClearTapped)
    });
    assert!(envelope.payload.is_none());
    assert_eq!(
        envelope.error,
        Some(RustError::Error(
            "Invalid privacy screen request".to_owned()
        ))
    );
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, PrivacyScreenRequest)> {
    vec![
        ("clear1", request(ClearTapped)),
        ("clear2", request(ClearConfirmed)),
        (
            "badVersion",
            PrivacyScreenRequest {
                version: 2,
                ..request(ClearTapped)
            },
        ),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<PrivacyScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/privacy_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
