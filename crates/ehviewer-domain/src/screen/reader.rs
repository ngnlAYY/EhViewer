//! The reader's own steps: the original `ReaderScreen.kt`.
//!
//! When the first pages show, the navigation overlay shows over them for a
//! new user or when it is set to show on every start, and the reader
//! forgets that the user is new. An archive that needs a password asks for
//! one: a blank password is rejected before the archive tries it, a wrong
//! one is rejected after, and dismissing the dialog leaves the reader.
//!
//! The password never reaches Rust: a request says only whether it is blank
//! and whether the archive accepted it. Which source a gallery opens is
//! `ehviewer_domain::reader_navigation`'s; the reader's settings are preferences
//! that `Settings` backs (C3). Nothing is kept between steps: each request
//! carries the facts its step reads.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "readerScreen";
/// The largest request accepted, in CBOR bytes: a version, an action and a
/// few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid reader screen request";

/// What happened in the reader, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReaderScreenAction {
    /// The first pages show; `newUser` and `onStart` are the overlay's
    /// settings.
    Opened,
    /// The password dialog's button, with whether the text is `blank`.
    PasswordEntered,
    /// The archive tried the password, with whether it `accepted` it.
    PasswordTried,
    /// The password dialog was dismissed.
    PasswordDismissed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only one action carries."
)]
pub struct ReaderScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: ReaderScreenAction,
    /// `opened`: whether the user is new to the reader.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_user: bool,
    /// `opened`: whether the overlay shows on every start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_start: bool,
    /// `passwordEntered`: whether the password is blank.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blank: bool,
    /// `passwordTried`: whether the archive accepted the password.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accepted: bool,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReaderScreenEffectKind {
    /// Show the navigation overlay over the first pages.
    ShowOverlay,
    /// Forget that the user is new, so the overlay does not show again.
    ForgetNewUser,
    /// Say the password cannot be empty and keep the dialog open.
    RejectEmpty,
    /// Let the archive try the password; report `passwordTried`.
    TryPassword,
    /// Say the password is wrong and keep the dialog open.
    RejectWrong,
    /// Leave the reader.
    Leave,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderScreenPlan {
    /// What Android runs, in order; none accepts a tried password.
    pub effects: Vec<ReaderScreenEffectKind>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &ReaderScreenRequest) -> ApiEnvelope<ReaderScreenPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// Whether `request` carries only the flags its action reads.
const fn carries_only_its_flags(request: &ReaderScreenRequest) -> bool {
    use ReaderScreenAction::{Opened, PasswordEntered, PasswordTried};
    let action = request.action;
    (matches!(action, Opened) || !(request.new_user || request.on_start))
        && (matches!(action, PasswordEntered) || !request.blank)
        && (matches!(action, PasswordTried) || !request.accepted)
}

fn plan(request: &ReaderScreenRequest) -> Option<ReaderScreenPlan> {
    use ReaderScreenAction as Action;
    use ReaderScreenEffectKind::{
        ForgetNewUser, Leave, RejectEmpty, RejectWrong, ShowOverlay, TryPassword,
    };
    if request.version != API_VERSION || !carries_only_its_flags(request) {
        return None;
    }
    let effects = match request.action {
        Action::Opened => {
            let mut effects = Vec::new();
            if request.new_user || request.on_start {
                effects.push(ShowOverlay);
            }
            if request.new_user {
                effects.push(ForgetNewUser);
            }
            effects
        }
        Action::PasswordEntered if request.blank => vec![RejectEmpty],
        Action::PasswordEntered => vec![TryPassword],
        Action::PasswordTried if request.accepted => vec![],
        Action::PasswordTried => vec![RejectWrong],
        Action::PasswordDismissed => vec![Leave],
    };
    Some(ReaderScreenPlan { effects })
}

#[cfg(test)]
mod tests;
