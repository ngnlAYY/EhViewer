//! The account button's steps and the image limits it shows: the original
//! `AvatarIcon.kt`.
//!
//! Signed in, a click refreshes the image limits and shows them in a dialog
//! while they load. A refresh drops a failed answer first, so the dialog
//! shows the spinner again, and keeps a loaded one, which the dialog dims
//! until the new one arrives. The dialog shows a meter when the account has
//! a maximum, says whether the limits are restricted, normal or counted, and
//! offers a paid reset when it costs anything; the reset drops the limits,
//! resets them and refreshes. As a guest, a click asks to sign in and then
//! signs out, which leads to the sign-in screen.
//!
//! The loaded limits stay in Android's shared flow, as the original kept
//! them; each request carries the facts its step reads.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "imageLimits";
/// The largest request accepted, in CBOR bytes: a version, an action and
/// five numbers.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid image limits request";

/// What happened to the account button, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageLimitsAction {
    /// The signed-in button.
    Tapped,
    /// The guest button.
    GuestTapped,
    /// A refresh reached the shared limits; `failed` says the shown answer
    /// is a failure.
    RefreshStarted,
    /// The limits loaded, with `limits` and `funds`.
    Fetched,
    /// The dialog's reset button.
    ResetTapped,
}

/// The account's image limits, as the home page shows them.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Images viewed.
    pub current: i32,
    /// The limit: `-1` when restricted, `0` when normal.
    pub maximum: i32,
    /// What a reset costs, in GP.
    pub reset_cost: i32,
}

/// The account's funds.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Funds {
    /// Gallery points.
    pub gp: i32,
    /// Credits.
    pub credit: i32,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageLimitsRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: ImageLimitsAction,
    /// `refreshStarted`: whether the shown answer is a failure.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// `fetched`: the limits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Limits>,
    /// `fetched`: the funds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funds: Option<Funds>,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageLimitsEffectKind {
    /// Ask the shared limits to refresh; they report `refreshStarted`.
    RefreshLimits,
    /// Show the limits dialog until it is dismissed.
    ShowLimits,
    /// Drop the shown answer, so the dialog shows the spinner.
    ClearLimits,
    /// Load the limits and funds; report `fetched`, or keep the failure's
    /// text.
    FetchLimits,
    /// Pay for a reset of the limits.
    ResetLimits,
    /// Ask whether to sign in; ends the steps when dismissed.
    ConfirmSignIn,
    /// Sign out, which leads to the sign-in screen.
    SignOut,
}

/// What the original's dialog says about the limits.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LimitsSummary {
    /// The maximum is `-1`.
    Restricted,
    /// The maximum is `0`.
    Normal,
    /// Any other maximum: the images viewed of the maximum.
    Count,
}

/// What the dialog renders for loaded limits.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageLimitsView {
    /// Whether the meter of images viewed shows: the maximum is positive.
    pub meter: bool,
    /// What the dialog says about the limits.
    pub summary: LimitsSummary,
    /// Images viewed.
    pub current: i32,
    /// The limit.
    pub maximum: i32,
    /// Gallery points.
    pub gp: i32,
    /// Credits.
    pub credit: i32,
    /// What a reset costs, present only when it costs anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_cost: Option<i32>,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageLimitsPlan {
    /// What Android runs, in order.
    pub effects: Vec<ImageLimitsEffectKind>,
    /// `fetched`: what the dialog renders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ImageLimitsView>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &ImageLimitsRequest) -> ApiEnvelope<ImageLimitsPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// The original dialog's reading of loaded limits.
const fn view(limits: Limits, funds: Funds) -> ImageLimitsView {
    ImageLimitsView {
        meter: limits.maximum > 0,
        summary: match limits.maximum {
            -1 => LimitsSummary::Restricted,
            0 => LimitsSummary::Normal,
            _ => LimitsSummary::Count,
        },
        current: limits.current,
        maximum: limits.maximum,
        gp: funds.gp,
        credit: funds.credit,
        reset_cost: if limits.reset_cost > 0 {
            Some(limits.reset_cost)
        } else {
            None
        },
    }
}

fn plan(request: &ImageLimitsRequest) -> Option<ImageLimitsPlan> {
    use ImageLimitsAction as Action;
    use ImageLimitsEffectKind::{
        ClearLimits, ConfirmSignIn, FetchLimits, RefreshLimits, ResetLimits, ShowLimits, SignOut,
    };
    let fetched = request.action == Action::Fetched;
    if request.version != API_VERSION
        || (request.action != Action::RefreshStarted && request.failed)
        || (!fetched && (request.limits.is_some() || request.funds.is_some()))
    {
        return None;
    }
    let (effects, view) = match request.action {
        Action::Tapped => (vec![RefreshLimits, ShowLimits], None),
        Action::GuestTapped => (vec![ConfirmSignIn, SignOut], None),
        // Only a failure is dropped; loaded limits stay, dimmed, until the
        // new ones arrive.
        Action::RefreshStarted if request.failed => (vec![ClearLimits, FetchLimits], None),
        Action::RefreshStarted => (vec![FetchLimits], None),
        Action::Fetched => (vec![], Some(view(request.limits?, request.funds?))),
        Action::ResetTapped => (vec![ClearLimits, ResetLimits, RefreshLimits], None),
    };
    Some(ImageLimitsPlan { effects, view })
}

#[cfg(test)]
mod tests;
