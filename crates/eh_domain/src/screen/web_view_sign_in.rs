//! The `WebView` sign-in screen's state: the original
//! `WebViewSignInScreen.kt`, which signs in through the site's own page.
//!
//! The original kept two values in `remember`: the session attempt, whose
//! presence shows the `WebView`, and whether a completion is in flight. Its
//! `LaunchedEffect` began the attempt, then watched the page's loading state.
//! Once a page stopped loading while no completion was in flight, a
//! Cloudflare clearance turned the "Desktop site" setting off and the
//! identity cookies completed the sign-in; the watch waited for that
//! completion, and later pages did nothing. A committed sign-in destroyed the
//! `WebView`; a superseded or failed one also left the screen.
//!
//! Rust keeps the phase and decides each step. Android keeps the attempt's
//! token, reads the cookie store's facts and runs the steps. The state stays
//! in `remember`, as the original's values did. An action that arrives in a
//! phase that does not expect it changes nothing.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "webViewSignInScreen";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid WebView sign-in screen request";
const INVALID_STATE: &str = "Invalid WebView sign-in screen state";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WebViewSignInScreenAction {
    /// A new screen; the only action without a state.
    Start,
    /// The screen's `LaunchedEffect` started.
    Launched,
    /// The session attempt began.
    AttemptBegun,
    /// The page's loading state changed: needs `finished`, and the cookie
    /// store's `cloudflareBypassed` and `signedIn`.
    PageChanged,
    /// The completion ended: needs `outcome`.
    SignInFinished,
}

/// How a completion ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInOutcome {
    /// The attempt committed the sign-in.
    Committed,
    /// A newer sign-in or sign-out superseded the attempt.
    Superseded,
    /// Flushing the cookies or the follow-up requests failed.
    Failed,
    /// The screen left while it ran.
    Cancelled,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebViewSignInScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: WebViewSignInScreenAction,
    /// `pageChanged`: the page stopped loading.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    /// `pageChanged`: the cookie store holds a Cloudflare clearance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cloudflare_bypassed: bool,
    /// `pageChanged`: the cookie store holds the identity cookies.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_in: bool,
    /// `signInFinished`: how the completion ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<SignInOutcome>,
}

/// What Compose renders.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebViewSignInScreenView {
    /// The attempt began, so the `WebView` shows the sign-in page.
    pub show_web_view: bool,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WebViewSignInScreenEffect {
    /// Begin a session attempt and keep its token; report `attemptBegun`.
    BeginSignIn,
    /// Report each change of the page's loading state as `pageChanged`, for
    /// as long as the screen stays; each report waits for the effects it
    /// returns.
    WatchPages,
    /// Turn the "Desktop site" setting off.
    DisableDesktopSite,
    /// Flush the cookie store, then complete the attempt with the follow-up
    /// requests; report `signInFinished`.
    CompleteSignIn,
    /// Destroy the `WebView`.
    DestroyWebView,
    /// Leave the screen.
    PopBack,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebViewSignInScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: WebViewSignInScreenView,
    /// What Android runs, in order.
    pub effects: Vec<WebViewSignInScreenEffect>,
}

/// Where the screen is.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    /// The `LaunchedEffect` has not started.
    New,
    /// The attempt is beginning.
    Beginning,
    /// The pages are watched.
    Watching,
    /// A completion is in flight.
    Completing,
    /// A completion ended; pages do nothing.
    Finished,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Deserialize, Serialize)]
struct WebViewSignInState {
    phase: Phase,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(
    request: &WebViewSignInScreenRequest,
) -> ApiEnvelope<WebViewSignInScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

fn plan(request: &WebViewSignInScreenRequest) -> Result<WebViewSignInScreenPlan, &'static str> {
    use WebViewSignInScreenAction as Action;
    use WebViewSignInScreenEffect as Effect;
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (Action::Start, None) => WebViewSignInState { phase: Phase::New },
        (Action::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?,
    };
    let mut effects = Vec::new();
    match (request.action, state.phase) {
        (Action::Launched, Phase::New) => {
            state.phase = Phase::Beginning;
            effects.push(Effect::BeginSignIn);
        }
        (Action::AttemptBegun, Phase::Beginning) => {
            state.phase = Phase::Watching;
            effects.push(Effect::WatchPages);
        }
        (Action::PageChanged, Phase::Watching) if request.finished => {
            if request.cloudflare_bypassed {
                effects.push(Effect::DisableDesktopSite);
            }
            if request.signed_in {
                state.phase = Phase::Completing;
                effects.push(Effect::CompleteSignIn);
            }
        }
        (Action::SignInFinished, Phase::Completing) => {
            state.phase = Phase::Finished;
            match request.outcome.ok_or(INVALID_REQUEST)? {
                SignInOutcome::Committed => effects.push(Effect::DestroyWebView),
                SignInOutcome::Superseded | SignInOutcome::Failed => {
                    effects.extend([Effect::DestroyWebView, Effect::PopBack]);
                }
                SignInOutcome::Cancelled => {}
            }
        }
        _ => {}
    }
    Ok(WebViewSignInScreenPlan {
        state: ByteBuf::from(serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?),
        view: WebViewSignInScreenView {
            show_web_view: !matches!(state.phase, Phase::New | Phase::Beginning),
        },
        effects,
    })
}

/// Whether the request carries only the fields its action reads.
fn carries_only_its_fields(request: &WebViewSignInScreenRequest) -> bool {
    let page = request.action == WebViewSignInScreenAction::PageChanged;
    let finished = request.action == WebViewSignInScreenAction::SignInFinished;
    (page || !(request.finished || request.cloudflare_bypassed || request.signed_in))
        && finished == request.outcome.is_some()
}

#[cfg(test)]
mod tests;
