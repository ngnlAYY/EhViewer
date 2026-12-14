use super::{
    AboutScreenAction, AboutScreenEffect, AboutScreenEffectKind, AboutScreenRequest, build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use AboutScreenAction::{CheckFinished, CheckTapped, Failed, UpdateConfirmed};
use AboutScreenEffectKind::{
    BackupDatabase, CheckForUpdate, ConfirmUpdate, DownloadUpdate, InstallUpdate, ShowFailed,
    ShowLatest,
};

fn request(action: AboutScreenAction) -> AboutScreenRequest {
    AboutScreenRequest {
        version: 1,
        action,
        found: false,
        backup: false,
    }
}

fn effects(request: &AboutScreenRequest) -> Vec<AboutScreenEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "aboutScreen")
    );
    envelope.payload.expect("a plan").effects
}

fn kinds(request: &AboutScreenRequest) -> Vec<AboutScreenEffectKind> {
    effects(request).iter().map(|effect| effect.kind).collect()
}

fn rejected(request: &AboutScreenRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid about screen request".to_owned()))
}

#[test]
fn the_row_checks_whatever_the_interval() {
    assert_eq!(
        effects(&request(CheckTapped)),
        vec![AboutScreenEffect {
            kind: CheckForUpdate,
            force: true,
        }]
    );
}

#[test]
fn a_found_release_is_offered_and_otherwise_the_app_is_up_to_date() {
    let found = AboutScreenRequest {
        found: true,
        ..request(CheckFinished)
    };
    assert_eq!(kinds(&found), vec![ConfirmUpdate]);
    assert_eq!(kinds(&request(CheckFinished)), vec![ShowLatest]);
}

#[test]
fn an_accepted_release_is_backed_up_only_when_asked_then_downloaded_and_installed() {
    let backup = AboutScreenRequest {
        backup: true,
        ..request(UpdateConfirmed)
    };
    assert_eq!(
        kinds(&backup),
        vec![BackupDatabase, DownloadUpdate, InstallUpdate]
    );
    assert_eq!(
        kinds(&request(UpdateConfirmed)),
        vec![DownloadUpdate, InstallUpdate]
    );
    assert!(effects(&backup).iter().all(|effect| !effect.force));
}

#[test]
fn a_failure_shows_the_failure() {
    assert_eq!(kinds(&request(Failed)), vec![ShowFailed]);
}

#[test]
fn another_version_and_stray_flags_are_rejected() {
    assert!(rejected(&AboutScreenRequest {
        version: 2,
        ..request(CheckTapped)
    }));
    for action in [CheckTapped, UpdateConfirmed, Failed] {
        assert!(rejected(&AboutScreenRequest {
            found: true,
            ..request(action)
        }));
    }
    for action in [CheckTapped, CheckFinished, Failed] {
        assert!(rejected(&AboutScreenRequest {
            backup: true,
            ..request(action)
        }));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, AboutScreenRequest)> {
    vec![
        ("check", request(CheckTapped)),
        (
            "found",
            AboutScreenRequest {
                found: true,
                ..request(CheckFinished)
            },
        ),
        ("latest", request(CheckFinished)),
        (
            "confirmedWithBackup",
            AboutScreenRequest {
                backup: true,
                ..request(UpdateConfirmed)
            },
        ),
        ("confirmed", request(UpdateConfirmed)),
        ("failed", request(Failed)),
        (
            "badVersion",
            AboutScreenRequest {
                version: 2,
                ..request(CheckTapped)
            },
        ),
        (
            "badFlag",
            AboutScreenRequest {
                backup: true,
                ..request(CheckTapped)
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
            serde_cbor::from_slice::<AboutScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/about_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
