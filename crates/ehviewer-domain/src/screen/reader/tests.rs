use super::{
    ReaderScreenAction, ReaderScreenEffectKind, ReaderScreenPlan, ReaderScreenRequest,
    build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use ReaderScreenAction::{Opened, PasswordDismissed, PasswordEntered, PasswordTried};
use ReaderScreenEffectKind::{
    ForgetNewUser, Leave, RejectEmpty, RejectWrong, ShowOverlay, TryPassword,
};

const fn request(action: ReaderScreenAction) -> ReaderScreenRequest {
    ReaderScreenRequest {
        version: 1,
        action,
        new_user: false,
        on_start: false,
        blank: false,
        accepted: false,
    }
}

const fn opened(new_user: bool, on_start: bool) -> ReaderScreenRequest {
    ReaderScreenRequest {
        new_user,
        on_start,
        ..request(Opened)
    }
}

const fn entered(blank: bool) -> ReaderScreenRequest {
    ReaderScreenRequest {
        blank,
        ..request(PasswordEntered)
    }
}

const fn tried(accepted: bool) -> ReaderScreenRequest {
    ReaderScreenRequest {
        accepted,
        ..request(PasswordTried)
    }
}

fn effects(request: &ReaderScreenRequest) -> Vec<ReaderScreenEffectKind> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "readerScreen")
    );
    let ReaderScreenPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &ReaderScreenRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid reader screen request".to_owned()))
}

#[test]
fn the_overlay_shows_for_a_new_user_or_on_every_start() {
    assert_eq!(effects(&opened(false, false)), vec![]);
    assert_eq!(
        effects(&opened(true, false)),
        vec![ShowOverlay, ForgetNewUser]
    );
    assert_eq!(effects(&opened(false, true)), vec![ShowOverlay]);
    assert_eq!(
        effects(&opened(true, true)),
        vec![ShowOverlay, ForgetNewUser]
    );
}

#[test]
fn a_blank_password_is_rejected_before_the_archive_tries_it() {
    assert_eq!(effects(&entered(true)), vec![RejectEmpty]);
    assert_eq!(effects(&entered(false)), vec![TryPassword]);
}

#[test]
fn a_tried_password_is_accepted_or_called_wrong() {
    assert_eq!(effects(&tried(true)), vec![]);
    assert_eq!(effects(&tried(false)), vec![RejectWrong]);
}

#[test]
fn a_dismissed_password_leaves_the_reader() {
    assert_eq!(effects(&request(PasswordDismissed)), vec![Leave]);
}

#[test]
fn malformed_requests_are_rejected() {
    assert!(rejected(&ReaderScreenRequest {
        version: 2,
        ..request(Opened)
    }));
    assert!(rejected(&ReaderScreenRequest {
        new_user: true,
        ..request(PasswordDismissed)
    }));
    assert!(rejected(&ReaderScreenRequest {
        on_start: true,
        ..entered(false)
    }));
    assert!(rejected(&ReaderScreenRequest {
        blank: true,
        ..tried(true)
    }));
    assert!(rejected(&ReaderScreenRequest {
        accepted: true,
        ..opened(true, false)
    }));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, ReaderScreenRequest)> {
    vec![
        ("opened", opened(false, false)),
        ("newUser", opened(true, false)),
        ("onStart", opened(false, true)),
        ("newUserOnStart", opened(true, true)),
        ("blank", entered(true)),
        ("entered", entered(false)),
        ("accepted", tried(true)),
        ("wrong", tried(false)),
        ("dismissed", request(PasswordDismissed)),
        (
            "badVersion",
            ReaderScreenRequest {
                version: 2,
                ..request(Opened)
            },
        ),
        (
            "badFlag",
            ReaderScreenRequest {
                blank: true,
                ..request(Opened)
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
            serde_cbor::from_slice::<ReaderScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/reader_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
