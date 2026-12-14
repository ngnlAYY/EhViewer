//! The history screen's state: the original `HistoryScreen.kt`.
//!
//! The original saves the applied search keyword with `rememberSaveable`.
//! Applying a search keeps its keyword and refreshes the list, which pages the
//! history's matches for a keyword and the whole history without one; an
//! empty list says there is no history, or with a keyword that nothing
//! matched. The search bar's clear button asks first and then clears the
//! history, and a gallery swiped away leaves the history.
//!
//! Android keeps the state between calls as opaque bytes, saved with the
//! screen's instance state. A recreated screen sends `restore` and keeps its
//! keyword. The list, the swiped gallery and the dialog stay in Android.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "historyScreen";
/// The largest request accepted, in CBOR bytes: the state and an applied
/// keyword, each a search field's text.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;
const INVALID_REQUEST: &str = "Invalid history screen request";
const INVALID_STATE: &str = "Invalid history screen state";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryScreenAction {
    /// A new screen; the only action without a state.
    Start,
    /// Android recreated the screen from its saved state.
    Restore,
    /// The search bar applied `keyword`, which may be empty.
    SearchApplied,
    /// The search bar's clear button.
    ClearTapped,
    /// The user confirmed clearing the history.
    ClearConfirmed,
    /// A gallery was swiped away.
    GalleryDismissed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: HistoryScreenAction,
    /// `searchApplied`: the applied keyword.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,
}

/// What an empty list says.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryEmptyHint {
    /// No gallery was viewed yet.
    NoHistory,
    /// Nothing matched the keyword.
    NoMatch,
}

/// What Compose renders.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryScreenView {
    /// The keyword the list searches the history for; absent when it pages
    /// the whole history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// What the list says when it is empty.
    pub empty_hint: HistoryEmptyHint,
}

/// An effect Android runs, in order. Each acts on what the request named.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryScreenEffect {
    /// Reload the list from the view's search.
    RefreshList,
    /// Ask whether to clear the history; report `clearConfirmed` if so.
    ConfirmClear,
    /// Clear the history.
    ClearHistory,
    /// Delete the swiped gallery from the history.
    DeleteGallery,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: HistoryScreenView,
    /// What Android runs, in order.
    pub effects: Vec<HistoryScreenEffect>,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryState {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    keyword: String,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &HistoryScreenRequest) -> ApiEnvelope<HistoryScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

fn plan(request: &HistoryScreenRequest) -> Result<HistoryScreenPlan, &'static str> {
    if request.version != API_VERSION
        || request.keyword.is_some() != (request.action == HistoryScreenAction::SearchApplied)
    {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (HistoryScreenAction::Start, None) => HistoryState::default(),
        (HistoryScreenAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?,
    };
    let effects = match request.action {
        HistoryScreenAction::Start | HistoryScreenAction::Restore => Vec::new(),
        HistoryScreenAction::SearchApplied => {
            // The original refreshed the list after every search, the same
            // keyword included.
            state
                .keyword
                .clone_from(request.keyword.as_ref().ok_or(INVALID_REQUEST)?);
            vec![HistoryScreenEffect::RefreshList]
        }
        HistoryScreenAction::ClearTapped => vec![HistoryScreenEffect::ConfirmClear],
        HistoryScreenAction::ClearConfirmed => vec![HistoryScreenEffect::ClearHistory],
        HistoryScreenAction::GalleryDismissed => vec![HistoryScreenEffect::DeleteGallery],
    };
    let bytes = serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?;
    // The original searched for any keyword that is not empty, blanks too.
    let (search, empty_hint) = if state.keyword.is_empty() {
        (None, HistoryEmptyHint::NoHistory)
    } else {
        (Some(state.keyword), HistoryEmptyHint::NoMatch)
    };
    Ok(HistoryScreenPlan {
        state: ByteBuf::from(bytes),
        view: HistoryScreenView { search, empty_hint },
        effects,
    })
}

#[cfg(test)]
mod tests;
