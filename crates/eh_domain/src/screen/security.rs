//! The app lock's state: the original `SecurityScreen.kt`, which covers the
//! app until the user authenticates.
//!
//! The original keeps three values in `remember`, so none survives
//! recreation: `locked`, first the lock preference's value; whether an
//! authentication is running; and when the app was last left while unlocked,
//! first the moment the lock was created. When the app resumes with the lock
//! enabled and longer than the delay has passed since it was left, the lock
//! closes. When it pauses unlocked, it notes the time. While it is locked and
//! its window gains focus, it starts an authentication unless one is running.
//! Success opens the lock; any other result reports an error, which sends the
//! app to the background.
//!
//! Rust reads no clock: Android sends its monotonic time (`System.nanoTime`,
//! which Kotlin's `TimeSource.Monotonic` reads) with each action that needs
//! it, and Rust compares the elapsed time with the delay exactly, as Kotlin's
//! `Duration` does. The window's focus is reported only while the lock covers
//! the app, as the original collected it only then; a report that arrives
//! after the lock opened starts nothing. The state stays in Compose's
//! `remember` as opaque bytes.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "securityScreen";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid security screen request";
const INVALID_STATE: &str = "Invalid security screen state";
const NANOS_PER_MINUTE: i128 = 60_000_000_000;

/// What happened to the lock, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SecurityScreenAction {
    /// A new lock: needs `security` and `now`; the only action without a
    /// state.
    Start,
    /// The activity resumed: needs `security`, `delayMinutes` and `now`.
    Resumed,
    /// The activity paused, or the lock left the composition: needs `now`.
    Paused,
    /// The locked screen's window gained focus.
    WindowFocused,
    /// The authentication ended: `succeeded` says whether it succeeded.
    AuthenticationFinished,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: SecurityScreenAction,
    /// `start`, `resumed`: the lock preference is enabled.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub security: bool,
    /// `resumed`: the lock delay preference, in minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_minutes: Option<i32>,
    /// `start`, `resumed`, `paused`: Android's monotonic time, in
    /// nanoseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<i64>,
    /// `authenticationFinished`: the authentication succeeded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub succeeded: bool,
}

/// What Compose renders.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityScreenView {
    /// The lock covers the app.
    pub locked: bool,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SecurityScreenEffect {
    /// Start the system authentication; report `authenticationFinished`.
    LaunchAuthentication,
    /// The authentication failed: report the error, as the original's
    /// `onError` does.
    ReportError,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: SecurityScreenView,
    /// What Android runs, in order.
    pub effects: Vec<SecurityScreenEffect>,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SecurityState {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    locked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    authenticating: bool,
    /// When the app was last left unlocked, in Android's monotonic time.
    left_at: i64,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &SecurityScreenRequest) -> ApiEnvelope<SecurityScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

fn plan(request: &SecurityScreenRequest) -> Result<SecurityScreenPlan, &'static str> {
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    let now = || request.now.ok_or(INVALID_REQUEST);
    let mut state = match (request.action, request.state.as_deref()) {
        (SecurityScreenAction::Start, None) => SecurityState {
            locked: request.security,
            authenticating: false,
            left_at: now()?,
        },
        (SecurityScreenAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => decode(bytes)?,
    };
    let mut effects = Vec::new();
    match request.action {
        SecurityScreenAction::Start => {}
        SecurityScreenAction::Resumed => {
            let delay =
                i128::from(request.delay_minutes.ok_or(INVALID_REQUEST)?) * NANOS_PER_MINUTE;
            if request.security && i128::from(now()?) - i128::from(state.left_at) > delay {
                state.locked = true;
            }
        }
        SecurityScreenAction::Paused => {
            if !state.locked {
                state.left_at = now()?;
            }
        }
        SecurityScreenAction::WindowFocused => {
            if state.locked && !state.authenticating {
                state.authenticating = true;
                effects.push(SecurityScreenEffect::LaunchAuthentication);
            }
        }
        SecurityScreenAction::AuthenticationFinished => {
            state.authenticating = false;
            if request.succeeded {
                state.locked = false;
            } else {
                effects.push(SecurityScreenEffect::ReportError);
            }
        }
    }
    Ok(SecurityScreenPlan {
        state: ByteBuf::from(serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?),
        view: SecurityScreenView {
            locked: state.locked,
        },
        effects,
    })
}

/// Decodes a state: an authentication runs only while the lock is closed.
fn decode(bytes: &[u8]) -> Result<SecurityState, &'static str> {
    let state: SecurityState = serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?;
    if state.authenticating && !state.locked {
        Err(INVALID_STATE)
    } else {
        Ok(state)
    }
}

/// Whether the request carries exactly the fields its action reads.
fn carries_only_its_fields(request: &SecurityScreenRequest) -> bool {
    let (security, delay, now, succeeded) = match request.action {
        SecurityScreenAction::Start => (true, false, true, false),
        SecurityScreenAction::Resumed => (true, true, true, false),
        SecurityScreenAction::Paused => (false, false, true, false),
        SecurityScreenAction::WindowFocused => (false, false, false, false),
        SecurityScreenAction::AuthenticationFinished => (false, false, false, true),
    };
    (security || !request.security)
        && delay == request.delay_minutes.is_some()
        && now == request.now.is_some()
        && (succeeded || !request.succeeded)
}

#[cfg(test)]
mod tests;
