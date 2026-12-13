//! A gallery list's pull to refresh: the original `ui/main/GalleryList.kt`,
//! which the gallery lists and the favourites share.
//!
//! A pull is offered only while the list's reload has settled. A pull at
//! the list's start (no page before it to load) asks the screen to reload
//! the list; anywhere else it loads again what failed, such as the page
//! before the list. Either way the refresh indicator shows until the list's
//! next load state in which neither a reload nor a load before the list
//! runs.
//!
//! Nothing is kept between steps: each request carries whether the list is
//! at its start or whether its reload has settled. The load states and the
//! list stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "listPull";
/// The largest request accepted, in CBOR bytes: a request is a flag.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid list pull request";

/// What happened on the list.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PullAction {
    /// The list shows; `settled` says whether its reload has.
    PullShown,
    /// The list was pulled down; `atStart` says whether there is no page
    /// before it to load.
    Pulled,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: PullAction,
    /// `pullShown`: whether the list's reload has settled.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settled: bool,
    /// `pulled`: whether there is no page before the list to load.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_start: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PullEffect {
    /// Let the list be pulled down.
    OfferPull,
    /// Show the refresh indicator.
    ShowRefreshing,
    /// Ask the screen to reload the list.
    Reload,
    /// Load again what failed to load.
    RetryFailed,
    /// Wait for the list's next load state in which neither a reload nor a
    /// load before the list runs.
    AwaitLoads,
    /// Hide the refresh indicator.
    HideRefreshing,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullPlan {
    /// What Android runs, in order.
    pub effects: Vec<PullEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &PullRequest) -> ApiEnvelope<PullPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

fn plan(request: &PullRequest) -> Option<PullPlan> {
    use PullEffect::{AwaitLoads, HideRefreshing, OfferPull, Reload, RetryFailed, ShowRefreshing};
    if request.version != API_VERSION {
        return None;
    }
    let effects = match request.action {
        PullAction::PullShown if request.at_start => return None,
        PullAction::PullShown if request.settled => vec![OfferPull],
        PullAction::PullShown => Vec::new(),
        PullAction::Pulled if request.settled => return None,
        PullAction::Pulled => {
            let load = if request.at_start {
                Reload
            } else {
                RetryFailed
            };
            vec![ShowRefreshing, load, AwaitLoads, HideRefreshing]
        }
    };
    Some(PullPlan { effects })
}

#[cfg(test)]
mod tests;
