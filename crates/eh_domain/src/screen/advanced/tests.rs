use super::{
    AdvancedScreenAction, AdvancedScreenEffect, AdvancedScreenEffectKind, AdvancedScreenPlan,
    AdvancedScreenRequest, build_envelope,
};
use crate::contracts::RustError;
use serde_bytes::ByteBuf;
use std::fmt::Write as _;

use AdvancedScreenAction::{
    BackupFailed, BackupTapped, ExportPicked, Exported, FavoritesLoaded, ImportPicked, Imported,
    LogDumped, LogPicked,
};
use AdvancedScreenEffectKind::{
    DumpLog, ExportDatabase, ImportDatabase, LoadFavorites, LoadNextFavorites, ShowBackupFailed,
    ShowBackupNothing, ShowBackupProgress, ShowBackupSucceeded, ShowExportFailed, ShowExported,
    ShowImportFailed, ShowImported, ShowLogDumpFailed, ShowLogDumped, StoreFavorites,
    WaitDownloadDelay,
};

fn request(action: AdvancedScreenAction) -> AdvancedScreenRequest {
    AdvancedScreenRequest {
        version: 1,
        state: None,
        action,
        picked: false,
        succeeded: false,
        count: None,
        counts: vec![],
        has_next: false,
    }
}

fn picked(action: AdvancedScreenAction) -> AdvancedScreenRequest {
    AdvancedScreenRequest {
        picked: true,
        ..request(action)
    }
}

fn succeeded(action: AdvancedScreenAction) -> AdvancedScreenRequest {
    AdvancedScreenRequest {
        succeeded: true,
        ..request(action)
    }
}

fn page(state: &ByteBuf, count: i32, counts: &[i32], has_next: bool) -> AdvancedScreenRequest {
    AdvancedScreenRequest {
        state: Some(state.clone()),
        count: Some(count),
        counts: counts.to_vec(),
        has_next,
        ..request(FavoritesLoaded)
    }
}

fn answer(request: &AdvancedScreenRequest) -> AdvancedScreenPlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "advancedScreen")
    );
    envelope.payload.expect("a plan")
}

fn kinds(request: &AdvancedScreenRequest) -> Vec<AdvancedScreenEffectKind> {
    answer(request)
        .effects
        .iter()
        .map(|effect| effect.kind)
        .collect()
}

fn rejected(request: &AdvancedScreenRequest, message: &str) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none() && envelope.error == Some(RustError::Error(message.to_owned()))
}

const fn progress(received: i32, total: i32) -> AdvancedScreenEffect {
    AdvancedScreenEffect {
        kind: ShowBackupProgress,
        received: Some(received),
        total: Some(total),
    }
}

const fn plain(kind: AdvancedScreenEffectKind) -> AdvancedScreenEffect {
    AdvancedScreenEffect {
        kind,
        received: None,
        total: None,
    }
}

fn backup_state() -> ByteBuf {
    answer(&request(BackupTapped)).state.expect("a state")
}

#[test]
fn a_picked_document_runs_its_step_and_none_runs_nothing() {
    assert_eq!(kinds(&picked(LogPicked)), vec![DumpLog]);
    assert_eq!(kinds(&picked(ExportPicked)), vec![ExportDatabase]);
    assert_eq!(kinds(&picked(ImportPicked)), vec![ImportDatabase]);
    for action in [LogPicked, ExportPicked, ImportPicked] {
        let plan = answer(&request(action));
        assert!(plan.effects.is_empty() && plan.state.is_none());
    }
}

#[test]
fn each_step_says_whether_it_worked() {
    assert_eq!(kinds(&succeeded(LogDumped)), vec![ShowLogDumped]);
    assert_eq!(kinds(&request(LogDumped)), vec![ShowLogDumpFailed]);
    assert_eq!(kinds(&succeeded(Exported)), vec![ShowExported]);
    assert_eq!(kinds(&request(Exported)), vec![ShowExportFailed]);
    assert_eq!(kinds(&succeeded(Imported)), vec![ShowImported]);
    assert_eq!(kinds(&request(Imported)), vec![ShowImportFailed]);
}

#[test]
fn a_backup_stores_each_page_and_counts_against_the_first_total() {
    let start = answer(&request(BackupTapped));
    assert_eq!(start.effects, vec![plain(LoadFavorites)]);
    let first = answer(&page(&backup_state(), 2, &[3, 2], true));
    assert_eq!(
        first.effects,
        vec![
            plain(StoreFavorites),
            progress(2, 5),
            plain(WaitDownloadDelay),
            plain(LoadNextFavorites),
        ]
    );
    // A later page's counts do not change the total.
    let last = answer(&page(&first.state.expect("a state"), 3, &[9, 9], false));
    assert!(last.state.is_none());
    assert_eq!(
        last.effects,
        vec![
            plain(StoreFavorites),
            progress(5, 5),
            plain(ShowBackupSucceeded),
        ]
    );
}

#[test]
fn a_total_of_zero_is_taken_again_and_sums_wrap() {
    let first = answer(&page(&backup_state(), 1, &[0, 0], true));
    assert_eq!(first.effects[1], progress(1, 0));
    let next = answer(&page(
        &first.state.expect("a state"),
        1,
        &[i32::MAX, 2],
        true,
    ));
    assert_eq!(next.effects[1], progress(2, i32::MIN + 1));
}

#[test]
fn an_empty_page_has_nothing_to_back_up_and_still_succeeds() {
    let plan = answer(&page(&backup_state(), 0, &[], true));
    assert!(plan.state.is_none());
    assert_eq!(
        plan.effects
            .iter()
            .map(|effect| effect.kind)
            .collect::<Vec<_>>(),
        vec![ShowBackupNothing, ShowBackupSucceeded]
    );
    assert_eq!(kinds(&request(BackupFailed)), vec![ShowBackupFailed]);
}

#[test]
fn malformed_requests_are_rejected() {
    let invalid = "Invalid advanced screen request";
    assert!(rejected(
        &AdvancedScreenRequest {
            version: 2,
            ..request(BackupTapped)
        },
        invalid
    ));
    assert!(rejected(&picked(BackupTapped), invalid));
    assert!(rejected(&succeeded(LogPicked), invalid));
    assert!(rejected(
        &AdvancedScreenRequest {
            state: Some(backup_state()),
            ..request(BackupTapped)
        },
        invalid
    ));
    assert!(rejected(
        &AdvancedScreenRequest {
            count: None,
            ..page(&backup_state(), 1, &[], false)
        },
        invalid
    ));
    assert!(rejected(
        &AdvancedScreenRequest {
            counts: vec![1],
            ..request(BackupFailed)
        },
        invalid
    ));
    assert!(rejected(
        &AdvancedScreenRequest {
            has_next: true,
            ..request(BackupFailed)
        },
        invalid
    ));
    assert!(rejected(&page(&backup_state(), -1, &[], false), invalid));
    assert!(rejected(
        &page(&ByteBuf::from(vec![0xff]), 1, &[], false),
        "Invalid advanced screen state"
    ));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, AdvancedScreenRequest)> {
    let start = backup_state();
    let first = answer(&page(&start, 2, &[3, 2], true))
        .state
        .expect("a state");
    vec![
        ("logPicked", picked(LogPicked)),
        ("logNotPicked", request(LogPicked)),
        ("logDumped", succeeded(LogDumped)),
        ("logDumpFailed", request(LogDumped)),
        ("exportPicked", picked(ExportPicked)),
        ("exported", succeeded(Exported)),
        ("exportFailed", request(Exported)),
        ("importPicked", picked(ImportPicked)),
        ("imported", succeeded(Imported)),
        ("importFailed", request(Imported)),
        ("backup", request(BackupTapped)),
        ("firstPage", page(&start, 2, &[3, 2], true)),
        ("lastPage", page(&first, 3, &[3, 2], false)),
        ("emptyPage", page(&start, 0, &[], false)),
        ("backupFailed", request(BackupFailed)),
        (
            "badVersion",
            AdvancedScreenRequest {
                version: 2,
                ..request(BackupTapped)
            },
        ),
        ("badState", page(&ByteBuf::from(vec![0xff]), 1, &[], false)),
        ("badFlag", picked(BackupTapped)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<AdvancedScreenRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/advanced_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
