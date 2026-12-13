//! The advanced settings screen's steps: the original `AdvancedScreen.kt`.
//!
//! The log dump, the database export and the import each run once the
//! system picker returns a document, and nothing runs without one; each then
//! says whether it worked. The favourites backup loads the cloud favourites
//! page by page, stores each page as local favourites and shows how many it
//! stored of the total the first page counts, waiting the download delay
//! before each next page. An empty page says there was nothing to back up
//! and ends the backup. The backup ends by saying it worked, also after an
//! empty page, as the original did, or by showing its failure.
//!
//! The other rows are preferences that `Settings` backs (C3), the language
//! menu and Android's "open by default" page. Only the backup keeps
//! anything between steps: its count, in the state each page's answer gives.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "advancedScreen";
/// The largest request accepted, in CBOR bytes: a version, an action, a
/// small state and a page's counts.
pub const MAX_REQUEST_BYTES: usize = 4096;
const INVALID_REQUEST: &str = "Invalid advanced screen request";
const INVALID_STATE: &str = "Invalid advanced screen state";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvancedScreenAction {
    /// The picker for the log dump closed; `picked` says whether it
    /// returned a document.
    LogPicked,
    /// The log dump ended; `succeeded` says whether it worked.
    LogDumped,
    /// The picker for the export closed, with `picked`.
    ExportPicked,
    /// The export ended, with `succeeded`.
    Exported,
    /// The picker for the import closed, with `picked`.
    ImportPicked,
    /// The import ended, with `succeeded`.
    Imported,
    /// The favourites backup row.
    BackupTapped,
    /// A favourites page loaded, with the backup's `state`, its gallery
    /// `count`, the per-slot `counts` and whether another page follows
    /// (`hasNext`).
    FavoritesLoaded,
    /// A backup step failed.
    BackupFailed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// `favoritesLoaded`: the state the previous answer gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: AdvancedScreenAction,
    /// `logPicked`, `exportPicked`, `importPicked`: whether the picker
    /// returned a document.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub picked: bool,
    /// `logDumped`, `exported`, `imported`: whether the step worked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub succeeded: bool,
    /// `favoritesLoaded`: the galleries on the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    /// `favoritesLoaded`: the page's per-slot favourite counts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counts: Vec<i32>,
    /// `favoritesLoaded`: whether another page follows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_next: bool,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvancedScreenEffectKind {
    /// Write the logs to the picked document; report `logDumped`.
    DumpLog,
    /// Show where the logs went.
    ShowLogDumped,
    /// Show that the log dump failed.
    ShowLogDumpFailed,
    /// Export the database to the picked document; report `exported`.
    ExportDatabase,
    /// Show where the database went.
    ShowExported,
    /// Show that the export failed.
    ShowExportFailed,
    /// Import the picked document; report `imported`.
    ImportDatabase,
    /// Show that the import worked.
    ShowImported,
    /// Show that the document could not be read.
    ShowImportFailed,
    /// Load the first favourites page; report `favoritesLoaded`.
    LoadFavorites,
    /// Store the loaded page as local favourites.
    StoreFavorites,
    /// Show `received` of `total`.
    ShowBackupProgress,
    /// Wait the download delay.
    WaitDownloadDelay,
    /// Load the page after the loaded one; report `favoritesLoaded`.
    LoadNextFavorites,
    /// Show that there was nothing to back up.
    ShowBackupNothing,
    /// Show that the backup worked.
    ShowBackupSucceeded,
    /// Show that the backup failed.
    ShowBackupFailed,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedScreenEffect {
    /// What to run.
    pub kind: AdvancedScreenEffectKind,
    /// `showBackupProgress`: the galleries stored so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received: Option<i32>,
    /// `showBackupProgress`: the favourites the first page counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<i32>,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedScreenPlan {
    /// The backup's state, for the page its effects load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What Android runs, in order.
    pub effects: Vec<AdvancedScreenEffect>,
}

/// A backup's count: the total the first page gave and the galleries
/// stored so far, as the original's `favTotal` and `favIndex`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupState {
    total: i32,
    received: i32,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &AdvancedScreenRequest) -> ApiEnvelope<AdvancedScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

/// An effect without numbers.
const fn effect(kind: AdvancedScreenEffectKind) -> AdvancedScreenEffect {
    AdvancedScreenEffect {
        kind,
        received: None,
        total: None,
    }
}

/// Whether `request` carries exactly the fields its action reads.
fn carries_only_its_fields(request: &AdvancedScreenRequest) -> bool {
    use AdvancedScreenAction::{
        ExportPicked, Exported, FavoritesLoaded, ImportPicked, Imported, LogDumped, LogPicked,
    };
    let action = request.action;
    let loaded = action == FavoritesLoaded;
    (matches!(action, LogPicked | ExportPicked | ImportPicked) || !request.picked)
        && (matches!(action, LogDumped | Exported | Imported) || !request.succeeded)
        && request.state.is_some() == loaded
        && request.count.is_some() == loaded
        && (loaded || (request.counts.is_empty() && !request.has_next))
}

fn plan(request: &AdvancedScreenRequest) -> Result<AdvancedScreenPlan, &'static str> {
    use AdvancedScreenAction as Action;
    use AdvancedScreenEffectKind::{
        DumpLog, ExportDatabase, ImportDatabase, LoadFavorites, ShowBackupFailed, ShowExportFailed,
        ShowExported, ShowImportFailed, ShowImported, ShowLogDumpFailed, ShowLogDumped,
    };
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    // Without a document the original ran nothing.
    let picked = |kind| {
        if request.picked {
            vec![effect(kind)]
        } else {
            vec![]
        }
    };
    let ended = |worked, failed| vec![effect(if request.succeeded { worked } else { failed })];
    let (state, effects) = match request.action {
        Action::LogPicked => (None, picked(DumpLog)),
        Action::LogDumped => (None, ended(ShowLogDumped, ShowLogDumpFailed)),
        Action::ExportPicked => (None, picked(ExportDatabase)),
        Action::Exported => (None, ended(ShowExported, ShowExportFailed)),
        Action::ImportPicked => (None, picked(ImportDatabase)),
        Action::Imported => (None, ended(ShowImported, ShowImportFailed)),
        Action::BackupTapped => (Some(BackupState::default()), vec![effect(LoadFavorites)]),
        Action::FavoritesLoaded => loaded(request)?,
        Action::BackupFailed => (None, vec![effect(ShowBackupFailed)]),
    };
    let state = state
        .map(|state| serde_cbor::to_vec(&state).map(ByteBuf::from))
        .transpose()
        .map_err(|_| INVALID_STATE)?;
    Ok(AdvancedScreenPlan { state, effects })
}

/// The original's `doBackup` for one loaded page.
fn loaded(
    request: &AdvancedScreenRequest,
) -> Result<(Option<BackupState>, Vec<AdvancedScreenEffect>), &'static str> {
    use AdvancedScreenEffectKind::{
        LoadNextFavorites, ShowBackupNothing, ShowBackupProgress, ShowBackupSucceeded,
        StoreFavorites, WaitDownloadDelay,
    };
    let bytes = request.state.as_ref().ok_or(INVALID_REQUEST)?;
    let mut state: BackupState = serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?;
    let count = request.count.ok_or(INVALID_REQUEST)?;
    if count < 0 {
        return Err(INVALID_REQUEST);
    }
    if count == 0 {
        return Ok((
            None,
            vec![effect(ShowBackupNothing), effect(ShowBackupSucceeded)],
        ));
    }
    // Kotlin's `Int` sums, which wrap; the first page that counts any sets
    // the total.
    if state.total == 0 {
        state.total = request
            .counts
            .iter()
            .fold(0, |sum: i32, count| sum.wrapping_add(*count));
    }
    state.received = state.received.wrapping_add(count);
    let progress = AdvancedScreenEffect {
        kind: ShowBackupProgress,
        received: Some(state.received),
        total: Some(state.total),
    };
    Ok(if request.has_next {
        (
            Some(state),
            vec![
                effect(StoreFavorites),
                progress,
                effect(WaitDownloadDelay),
                effect(LoadNextFavorites),
            ],
        )
    } else {
        (
            None,
            vec![
                effect(StoreFavorites),
                progress,
                effect(ShowBackupSucceeded),
            ],
        )
    })
}

#[cfg(test)]
mod tests;
