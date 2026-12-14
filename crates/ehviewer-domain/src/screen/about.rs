//! The about screen's update steps: the original `AboutScreen.kt` and the new
//! version dialog it shares with the startup check (`showNewVersion`).
//!
//! The check for updates row checks now, whatever the interval; a found
//! release is offered, otherwise a snackbar says the app is up to date. An
//! accepted release backs the database up first when the preference says so,
//! then downloads and installs the package. A failure anywhere in those steps
//! shows the failure snackbar; a dismissed dialog ends them quietly. The check
//! itself (`crate::update_policy`) and the other rows, which are preferences that
//! `Settings` backs (C3), are not this module's. The screen keeps nothing
//! between steps, so each answer depends only on the facts its action carries.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "aboutScreen";
/// The largest request accepted, in CBOR bytes: a version, an action and a
/// flag.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid about screen request";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AboutScreenAction {
    /// The check for updates row.
    CheckTapped,
    /// A check ended; `found` says whether it found a release.
    CheckFinished,
    /// The user accepted the release; `backup` is the backup preference.
    UpdateConfirmed,
    /// A step failed.
    Failed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: AboutScreenAction,
    /// `checkFinished`: whether the check found a release.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub found: bool,
    /// `updateConfirmed`: whether to back the database up first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub backup: bool,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AboutScreenEffectKind {
    /// Check for a release, ignoring the interval when `force`; report
    /// `checkFinished`.
    CheckForUpdate,
    /// Show the release and ask whether to download it; report
    /// `updateConfirmed` if so.
    ConfirmUpdate,
    /// Show that the app is up to date.
    ShowLatest,
    /// Show the failure.
    ShowFailed,
    /// Export the database next to the downloads.
    BackupDatabase,
    /// Download the release's package.
    DownloadUpdate,
    /// Install the downloaded package.
    InstallUpdate,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutScreenEffect {
    /// What to run.
    pub kind: AboutScreenEffectKind,
    /// `checkForUpdate`: whether to check whatever the interval.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub force: bool,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutScreenPlan {
    /// What Android runs, in order.
    pub effects: Vec<AboutScreenEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &AboutScreenRequest) -> ApiEnvelope<AboutScreenPlan> {
    match plan(request) {
        Some(effects) => ApiEnvelope::ok(API_VERSION, MODULE, AboutScreenPlan { effects }),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// An effect without a flag.
const fn effect(kind: AboutScreenEffectKind) -> AboutScreenEffect {
    AboutScreenEffect { kind, force: false }
}

fn plan(request: &AboutScreenRequest) -> Option<Vec<AboutScreenEffect>> {
    use AboutScreenEffectKind::{
        BackupDatabase, CheckForUpdate, ConfirmUpdate, DownloadUpdate, InstallUpdate, ShowFailed,
        ShowLatest,
    };
    let carries_only_its_fields = (request.action == AboutScreenAction::CheckFinished
        || !request.found)
        && (request.action == AboutScreenAction::UpdateConfirmed || !request.backup);
    if request.version != API_VERSION || !carries_only_its_fields {
        return None;
    }
    let effects = match request.action {
        // The row checks now, whatever the interval.
        AboutScreenAction::CheckTapped => vec![AboutScreenEffect {
            force: true,
            ..effect(CheckForUpdate)
        }],
        AboutScreenAction::CheckFinished if request.found => vec![effect(ConfirmUpdate)],
        AboutScreenAction::CheckFinished => vec![effect(ShowLatest)],
        AboutScreenAction::UpdateConfirmed => {
            let backup = request.backup.then_some(effect(BackupDatabase));
            backup
                .into_iter()
                .chain([effect(DownloadUpdate), effect(InstallUpdate)])
                .collect()
        }
        AboutScreenAction::Failed => vec![effect(ShowFailed)],
    };
    Some(effects)
}

#[cfg(test)]
mod tests;
