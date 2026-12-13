//! The download settings screen's location chooser: the original
//! `DownloadScreen.kt`.
//!
//! The location row first removes the default download directory if it is
//! empty. When it is kept, as it holds files, a warning offers a new
//! location, or a reset to the default directory if the location is
//! elsewhere; otherwise the system picker opens. Without a picker, Android
//! before 10 may ask for storage access and use the app directory on
//! external storage; anything else says the location is unavailable. A
//! picked tree becomes the location once it proves a writable directory,
//! and says the location is unavailable if not; a dismissed picker changes
//! nothing.
//!
//! The other rows are preferences that `Settings` backs (C3). Nothing is
//! kept between steps: each request carries the facts its step reads.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "downloadScreen";
/// The largest request accepted, in CBOR bytes: a version, an action and a
/// few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid download screen request";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadScreenAction {
    /// The download location row.
    LocationTapped,
    /// The default directory was removed if empty; `kept` says it holds
    /// files, and `atDefault` whether the location is that directory.
    DefaultDirectoryCleared,
    /// The warning's "pick a new location".
    NewLocationChosen,
    /// The warning's other button, with `atDefault`.
    WarningCancelled,
    /// No system picker exists; `legacy` says Android is older than 10.
    PickerMissing,
    /// The storage permission was answered, with `granted`.
    PermissionAnswered,
    /// Using the app directory ended, with `succeeded`.
    AppDirectoryUsed,
    /// The picker closed; `picked` says whether it returned a tree.
    TreePicked,
    /// Using the picked tree ended, with `succeeded`.
    TreeUsed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only one action carries."
)]
pub struct DownloadScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: DownloadScreenAction,
    /// `defaultDirectoryCleared`: whether the default directory holds files.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// `defaultDirectoryCleared`, `warningCancelled`: whether the location
    /// is the default directory.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_default: bool,
    /// `pickerMissing`: whether Android is older than 10.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub legacy: bool,
    /// `permissionAnswered`: whether storage access was granted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub granted: bool,
    /// `treePicked`: whether the picker returned a tree.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub picked: bool,
    /// `appDirectoryUsed`, `treeUsed`: whether the directory became the
    /// location.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub succeeded: bool,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadScreenEffectKind {
    /// Remove the default directory if it is empty; report
    /// `defaultDirectoryCleared`.
    ClearDefaultDirectory,
    /// Warn that the default directory is not empty, offering a reset when
    /// `reset`; report `newLocationChosen` or `warningCancelled`.
    WarnNotEmpty,
    /// Open the system picker; report `pickerMissing` without one, and
    /// `treePicked` when it closes.
    PickDirectory,
    /// Ask for storage access; report `permissionAnswered`.
    RequestStoragePermission,
    /// Make the app directory on external storage the location; report
    /// `appDirectoryUsed`.
    UseAppDirectory,
    /// Make the picked tree the location; report `treeUsed`.
    UseTree,
    /// Release the persisted document permissions.
    ReleasePermissions,
    /// Make the default directory the location.
    UseDefaultDirectory,
    /// Say the download location is unavailable.
    ShowCannotGetLocation,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadScreenEffect {
    /// What to run.
    pub kind: DownloadScreenEffectKind,
    /// `warnNotEmpty`: whether the warning offers a reset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reset: bool,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadScreenPlan {
    /// What Android runs, in order.
    pub effects: Vec<DownloadScreenEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &DownloadScreenRequest) -> ApiEnvelope<DownloadScreenPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// An effect without a reset.
const fn effect(kind: DownloadScreenEffectKind) -> DownloadScreenEffect {
    DownloadScreenEffect { kind, reset: false }
}

/// Whether `request` carries exactly the fields its action reads.
fn carries_only_its_fields(request: &DownloadScreenRequest) -> bool {
    use DownloadScreenAction::{
        AppDirectoryUsed, DefaultDirectoryCleared, PermissionAnswered, PickerMissing, TreePicked,
        TreeUsed, WarningCancelled,
    };
    let action = request.action;
    (action == DefaultDirectoryCleared || !request.kept)
        && (matches!(action, DefaultDirectoryCleared | WarningCancelled) || !request.at_default)
        && (action == PickerMissing || !request.legacy)
        && (action == PermissionAnswered || !request.granted)
        && (action == TreePicked || !request.picked)
        && (matches!(action, AppDirectoryUsed | TreeUsed) || !request.succeeded)
}

fn plan(request: &DownloadScreenRequest) -> Option<DownloadScreenPlan> {
    use DownloadScreenAction as Action;
    use DownloadScreenEffectKind::{
        ClearDefaultDirectory, PickDirectory, ReleasePermissions, RequestStoragePermission,
        ShowCannotGetLocation, UseAppDirectory, UseDefaultDirectory, UseTree, WarnNotEmpty,
    };
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return None;
    }
    // A step that did not work says the location is unavailable.
    let otherwise_unavailable = |worked: bool, next: Vec<DownloadScreenEffect>| {
        if worked {
            next
        } else {
            vec![effect(ShowCannotGetLocation)]
        }
    };
    let effects = match request.action {
        Action::LocationTapped => vec![effect(ClearDefaultDirectory)],
        // The original offered the reset only away from the default.
        Action::DefaultDirectoryCleared if request.kept => vec![DownloadScreenEffect {
            kind: WarnNotEmpty,
            reset: !request.at_default,
        }],
        Action::DefaultDirectoryCleared | Action::NewLocationChosen => {
            vec![effect(PickDirectory)]
        }
        Action::WarningCancelled if request.at_default => vec![],
        Action::WarningCancelled => vec![effect(ReleasePermissions), effect(UseDefaultDirectory)],
        // Only Android before 10 falls back to the app directory.
        Action::PickerMissing => {
            otherwise_unavailable(request.legacy, vec![effect(RequestStoragePermission)])
        }
        Action::PermissionAnswered => {
            otherwise_unavailable(request.granted, vec![effect(UseAppDirectory)])
        }
        Action::AppDirectoryUsed | Action::TreeUsed => {
            otherwise_unavailable(request.succeeded, vec![])
        }
        Action::TreePicked if request.picked => vec![effect(UseTree)],
        Action::TreePicked => vec![],
    };
    Some(DownloadScreenPlan { effects })
}

#[cfg(test)]
mod tests;
