use super::{
    DownloadScreenAction, DownloadScreenEffect, DownloadScreenEffectKind, DownloadScreenRequest,
    build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use DownloadScreenAction::{
    AppDirectoryUsed, DefaultDirectoryCleared, LocationTapped, NewLocationChosen,
    PermissionAnswered, PickerMissing, TreePicked, TreeUsed, WarningCancelled,
};
use DownloadScreenEffectKind::{
    ClearDefaultDirectory, PickDirectory, ReleasePermissions, RequestStoragePermission,
    ShowCannotGetLocation, UseAppDirectory, UseDefaultDirectory, UseTree, WarnNotEmpty,
};

const fn request(action: DownloadScreenAction) -> DownloadScreenRequest {
    DownloadScreenRequest {
        version: 1,
        action,
        kept: false,
        at_default: false,
        legacy: false,
        granted: false,
        picked: false,
        succeeded: false,
    }
}

const fn cleared(kept: bool, at_default: bool) -> DownloadScreenRequest {
    DownloadScreenRequest {
        kept,
        at_default,
        ..request(DefaultDirectoryCleared)
    }
}

const fn cancelled(at_default: bool) -> DownloadScreenRequest {
    DownloadScreenRequest {
        at_default,
        ..request(WarningCancelled)
    }
}

const fn missing(legacy: bool) -> DownloadScreenRequest {
    DownloadScreenRequest {
        legacy,
        ..request(PickerMissing)
    }
}

const fn answered(granted: bool) -> DownloadScreenRequest {
    DownloadScreenRequest {
        granted,
        ..request(PermissionAnswered)
    }
}

const fn picked(picked: bool) -> DownloadScreenRequest {
    DownloadScreenRequest {
        picked,
        ..request(TreePicked)
    }
}

const fn used(action: DownloadScreenAction, succeeded: bool) -> DownloadScreenRequest {
    DownloadScreenRequest {
        succeeded,
        ..request(action)
    }
}

fn effects(request: &DownloadScreenRequest) -> Vec<DownloadScreenEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "downloadScreen")
    );
    envelope.payload.expect("a plan").effects
}

fn kinds(request: &DownloadScreenRequest) -> Vec<DownloadScreenEffectKind> {
    effects(request).iter().map(|effect| effect.kind).collect()
}

fn rejected(request: &DownloadScreenRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid download screen request".to_owned(),
            ))
}

const fn warning(reset: bool) -> DownloadScreenEffect {
    DownloadScreenEffect {
        kind: WarnNotEmpty,
        reset,
    }
}

#[test]
fn a_tap_removes_an_empty_default_directory_first() {
    assert_eq!(kinds(&request(LocationTapped)), vec![ClearDefaultDirectory]);
}

#[test]
fn a_kept_default_directory_warns_and_offers_a_reset_only_away_from_it() {
    assert_eq!(effects(&cleared(true, false)), vec![warning(true)]);
    assert_eq!(effects(&cleared(true, true)), vec![warning(false)]);
}

#[test]
fn otherwise_the_picker_opens() {
    assert_eq!(kinds(&cleared(false, false)), vec![PickDirectory]);
    assert_eq!(kinds(&cleared(false, true)), vec![PickDirectory]);
    assert_eq!(kinds(&request(NewLocationChosen)), vec![PickDirectory]);
}

#[test]
fn the_warnings_other_button_resets_only_away_from_the_default() {
    assert_eq!(
        kinds(&cancelled(false)),
        vec![ReleasePermissions, UseDefaultDirectory]
    );
    assert!(kinds(&cancelled(true)).is_empty());
}

#[test]
fn without_a_picker_only_old_android_falls_back_to_the_app_directory() {
    assert_eq!(kinds(&missing(false)), vec![ShowCannotGetLocation]);
    assert_eq!(kinds(&missing(true)), vec![RequestStoragePermission]);
    assert_eq!(kinds(&answered(true)), vec![UseAppDirectory]);
    assert_eq!(kinds(&answered(false)), vec![ShowCannotGetLocation]);
    assert!(kinds(&used(AppDirectoryUsed, true)).is_empty());
    assert_eq!(
        kinds(&used(AppDirectoryUsed, false)),
        vec![ShowCannotGetLocation]
    );
}

#[test]
fn a_picked_tree_becomes_the_location_or_says_it_is_unavailable() {
    assert_eq!(kinds(&picked(true)), vec![UseTree]);
    assert!(kinds(&picked(false)).is_empty());
    assert!(kinds(&used(TreeUsed, true)).is_empty());
    assert_eq!(kinds(&used(TreeUsed, false)), vec![ShowCannotGetLocation]);
}

#[test]
fn malformed_requests_are_rejected() {
    assert!(rejected(&DownloadScreenRequest {
        version: 2,
        ..request(LocationTapped)
    }));
    assert!(rejected(&DownloadScreenRequest {
        kept: true,
        ..request(WarningCancelled)
    }));
    assert!(rejected(&DownloadScreenRequest {
        at_default: true,
        ..request(LocationTapped)
    }));
    assert!(rejected(&DownloadScreenRequest {
        legacy: true,
        ..request(PermissionAnswered)
    }));
    assert!(rejected(&DownloadScreenRequest {
        granted: true,
        ..request(PickerMissing)
    }));
    assert!(rejected(&DownloadScreenRequest {
        picked: true,
        ..request(TreeUsed)
    }));
    assert!(rejected(&DownloadScreenRequest {
        succeeded: true,
        ..request(TreePicked)
    }));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, DownloadScreenRequest)> {
    vec![
        ("tapped", request(LocationTapped)),
        ("keptAway", cleared(true, false)),
        ("keptAtDefault", cleared(true, true)),
        ("cleared", cleared(false, false)),
        ("clearedAtDefault", cleared(false, true)),
        ("newLocation", request(NewLocationChosen)),
        ("cancelledAway", cancelled(false)),
        ("cancelledAtDefault", cancelled(true)),
        ("pickerMissing", missing(false)),
        ("pickerMissingLegacy", missing(true)),
        ("granted", answered(true)),
        ("denied", answered(false)),
        ("appDirectoryUsed", used(AppDirectoryUsed, true)),
        ("appDirectoryFailed", used(AppDirectoryUsed, false)),
        ("treePicked", picked(true)),
        ("treeDismissed", picked(false)),
        ("treeUsed", used(TreeUsed, true)),
        ("treeFailed", used(TreeUsed, false)),
        (
            "badVersion",
            DownloadScreenRequest {
                version: 2,
                ..request(LocationTapped)
            },
        ),
        (
            "badFlag",
            DownloadScreenRequest {
                kept: true,
                ..request(LocationTapped)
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
            serde_cbor::from_slice::<DownloadScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/download_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
