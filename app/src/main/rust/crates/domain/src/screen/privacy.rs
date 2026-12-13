//! The privacy screen's steps: the original `PrivacyScreen.kt`.
//!
//! Clearing the search history asks first, then clears it and shows a
//! snackbar once it is cleared. The lock, its delay and the screenshot switch
//! are preference rows that `Settings` backs (C3). The screen keeps nothing
//! between taps, so each answer depends only on its action.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "privacyScreen";
/// The largest request accepted, in CBOR bytes: a version and an action.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid privacy screen request";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PrivacyScreenAction {
    /// The clear search history row.
    ClearTapped,
    /// The user confirmed clearing the search history.
    ClearConfirmed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: PrivacyScreenAction,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PrivacyScreenEffect {
    /// Ask whether to clear the search history; report `clearConfirmed` if
    /// so.
    ConfirmClear,
    /// Clear the search history.
    ClearHistory,
    /// Show that the search history was cleared.
    ShowCleared,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyScreenPlan {
    /// What Android runs, in order.
    pub effects: Vec<PrivacyScreenEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &PrivacyScreenRequest) -> ApiEnvelope<PrivacyScreenPlan> {
    if request.version != API_VERSION {
        return ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        );
    }
    let effects = match request.action {
        PrivacyScreenAction::ClearTapped => vec![PrivacyScreenEffect::ConfirmClear],
        // The original showed the snackbar once the history was cleared.
        PrivacyScreenAction::ClearConfirmed => vec![
            PrivacyScreenEffect::ClearHistory,
            PrivacyScreenEffect::ShowCleared,
        ],
    };
    ApiEnvelope::ok(API_VERSION, MODULE, PrivacyScreenPlan { effects })
}

#[cfg(test)]
mod tests;
