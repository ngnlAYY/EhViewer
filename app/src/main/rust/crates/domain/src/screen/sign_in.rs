//! The sign-in screen's state: the original `SignInScreen.kt` reducer
//! ([`ehviewer_signin::state`]) behind a V1 contract.
//!
//! Android keeps the state between calls as opaque bytes, saved with the
//! screen's instance state, and sends them back with each action. Each answer
//! is the next state, the view Compose renders and the effects Android runs in
//! order. Field text never crosses: Android sends whether each field is empty
//! when the form is submitted. Edits are not sent; they change nothing, so the
//! errors stay until the next submission, as in the original.
//!
//! A recreated screen sends `restore`: the original saves its flags with
//! `rememberSaveable` but keeps its job in `remember`, so the flags survive
//! and the job does not.

use ehviewer_signin::state::{
    FieldEmptiness, JobId, JobPhase, LoginAction, LoginEffect, LoginParts, LoginState,
    PasswordIcon, SignInOutcome,
};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "signInScreen";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 4 * 1024;
const INVALID_REQUEST: &str = "Invalid sign-in screen request";
const INVALID_STATE: &str = "Invalid sign-in screen state";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInScreenAction {
    /// A new screen; the only action without a state.
    Start,
    /// Android recreated the screen from its saved state.
    Restore,
    /// The sign-in button or the password field's keyboard action: needs
    /// `usernameEmpty` and `passwordEmpty`.
    Submit,
    /// The guest mode button.
    EnterGuest,
    /// The password visibility button.
    TogglePasswordVisibility,
    /// The register button.
    OpenRegistration,
    /// The `WebView` sign-in button.
    OpenWebView,
    /// The password sign-in finished: needs `job` and `outcome`.
    SignInCompleted,
    /// The sign-in failure dialog closed: needs `job`.
    FailureDialogCompleted,
    /// The guest request ended, however it ended: needs `job`.
    GuestCompleted,
}

/// How a password sign-in ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInScreenOutcome {
    /// The session accepted the sign-in.
    Accepted,
    /// The session had moved on to another attempt.
    Obsolete,
    /// The request or its follow-up failed; Android keeps the error.
    Failed,
    /// The job was cancelled.
    Cancelled,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: SignInScreenAction,
    /// `submit`: the username field is empty (not trimmed).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub username_empty: bool,
    /// `submit`: the password field is empty (not trimmed).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub password_empty: bool,
    /// The job an effect named, for the completion actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<u64>,
    /// `signInCompleted`: how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<SignInScreenOutcome>,
}

/// The password field's trailing icon.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInPasswordIcon {
    /// The error's information icon, which cannot be clicked.
    ErrorInfo,
    /// The visibility button: the password is hidden.
    Visibility,
    /// The visibility-off button: the password is shown.
    VisibilityOff,
}

/// What Compose renders.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The original screen's flags are independent."
)]
pub struct SignInScreenView {
    /// The username error text and icon.
    pub show_username_error: bool,
    /// The password error text and icon.
    pub show_password_error: bool,
    /// The password reveals only the last typed character.
    pub password_hidden: bool,
    /// The centered progress indicator.
    pub progress_indicator_visible: bool,
    /// A job is running, so sign-in and guest mode do nothing.
    pub busy: bool,
    /// The password field's trailing icon.
    pub password_icon: SignInPasswordIcon,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInScreenEffectKind {
    /// Clear the focus.
    ClearFocus,
    /// The progress indicator becomes `visible`; the view already shows it.
    SetProgressIndicatorVisible,
    /// Begin a session sign-in, sign in with the fields' text, then hand the
    /// name to the session; report `signInCompleted` with `job`.
    RequestPasswordSignIn,
    /// Enter guest mode; report `guestCompleted` with `job` however it ends.
    RequestGuest,
    /// Show the sign-in failure dialog with the error Android kept; report
    /// `failureDialogCompleted` with `job` when it closes.
    ShowSignInFailure,
    /// Open the registration page in the browser.
    OpenRegistration,
    /// Navigate to the `WebView` sign-in screen.
    NavigateWebViewSignIn,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInScreenEffect {
    /// What to run.
    pub kind: SignInScreenEffectKind,
    /// `setProgressIndicatorVisible`: the new visibility.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// The job the effect starts or belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<u64>,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: SignInScreenView,
    /// What Android runs, in order.
    pub effects: Vec<SignInScreenEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &SignInScreenRequest) -> ApiEnvelope<SignInScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

fn plan(request: &SignInScreenRequest) -> Result<SignInScreenPlan, &'static str> {
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (SignInScreenAction::Start, None) => LoginState::new(),
        (SignInScreenAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => decode(bytes)?,
    };
    let effects = if let Some(action) = login_action(request)? {
        state.apply(action)
    } else {
        if request.action == SignInScreenAction::Restore {
            state = state.restored();
        }
        Vec::new()
    };
    Ok(SignInScreenPlan {
        state: ByteBuf::from(encode(&state)?),
        view: view(&state),
        effects: effects.into_iter().map(effect).collect(),
    })
}

/// Whether the request leaves out every field its action does not read.
fn carries_only_its_fields(request: &SignInScreenRequest) -> bool {
    let (fields, job, outcome) = match request.action {
        SignInScreenAction::Submit => (true, false, false),
        SignInScreenAction::SignInCompleted => (false, true, true),
        SignInScreenAction::FailureDialogCompleted | SignInScreenAction::GuestCompleted => {
            (false, true, false)
        }
        _ => (false, false, false),
    };
    (fields || !(request.username_empty || request.password_empty))
        && (job || request.job.is_none())
        && (outcome || request.outcome.is_none())
}

/// The reducer action; `None` for `start` and `restore`.
fn login_action(request: &SignInScreenRequest) -> Result<Option<LoginAction>, &'static str> {
    let job = || request.job.map(JobId::new).ok_or(INVALID_REQUEST);
    Ok(Some(match request.action {
        SignInScreenAction::Start | SignInScreenAction::Restore => return Ok(None),
        SignInScreenAction::Submit => LoginAction::Submit(FieldEmptiness {
            username_empty: request.username_empty,
            password_empty: request.password_empty,
        }),
        SignInScreenAction::EnterGuest => LoginAction::EnterGuest,
        SignInScreenAction::TogglePasswordVisibility => LoginAction::TogglePasswordVisibility,
        SignInScreenAction::OpenRegistration => LoginAction::OpenRegistration,
        SignInScreenAction::OpenWebView => LoginAction::OpenWebView,
        SignInScreenAction::SignInCompleted => LoginAction::SignInCompleted {
            job: job()?,
            outcome: match request.outcome.ok_or(INVALID_REQUEST)? {
                SignInScreenOutcome::Accepted => SignInOutcome::Accepted,
                SignInScreenOutcome::Obsolete => SignInOutcome::Obsolete,
                SignInScreenOutcome::Failed => SignInOutcome::Failed,
                SignInScreenOutcome::Cancelled => SignInOutcome::Cancelled,
            },
        },
        SignInScreenAction::FailureDialogCompleted => {
            LoginAction::FailureDialogCompleted { job: job()? }
        }
        SignInScreenAction::GuestCompleted => LoginAction::GuestCompleted { job: job()? },
    }))
}

fn view(state: &LoginState) -> SignInScreenView {
    let view = state.view();
    SignInScreenView {
        show_username_error: view.show_username_error,
        show_password_error: view.show_password_error,
        password_hidden: view.password_hidden,
        progress_indicator_visible: view.progress_indicator_visible,
        busy: view.busy,
        password_icon: match view.password_icon {
            PasswordIcon::ErrorInfo => SignInPasswordIcon::ErrorInfo,
            PasswordIcon::Visibility => SignInPasswordIcon::Visibility,
            PasswordIcon::VisibilityOff => SignInPasswordIcon::VisibilityOff,
        },
    }
}

fn effect(effect: LoginEffect) -> SignInScreenEffect {
    let (kind, visible, job) = match effect {
        LoginEffect::ClearFocus => (SignInScreenEffectKind::ClearFocus, None, None),
        LoginEffect::SetProgressIndicatorVisible(visible) => (
            SignInScreenEffectKind::SetProgressIndicatorVisible,
            Some(visible),
            None,
        ),
        LoginEffect::RequestPasswordSignIn(job) => (
            SignInScreenEffectKind::RequestPasswordSignIn,
            None,
            Some(job),
        ),
        LoginEffect::RequestGuest(job) => (SignInScreenEffectKind::RequestGuest, None, Some(job)),
        LoginEffect::ShowSignInFailure(job) => {
            (SignInScreenEffectKind::ShowSignInFailure, None, Some(job))
        }
        LoginEffect::OpenRegistration => (SignInScreenEffectKind::OpenRegistration, None, None),
        LoginEffect::NavigateWebViewSignIn => {
            (SignInScreenEffectKind::NavigateWebViewSignIn, None, None)
        }
    };
    SignInScreenEffect {
        kind,
        visible,
        job: job.map(JobId::get),
    }
}

/// The phase of a stored job.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum StoredPhase {
    Password,
    FailureDialog,
    Guest,
}

/// A stored running job.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredJob {
    phase: StoredPhase,
    id: u64,
}

/// The bytes Android keeps: [`LoginParts`] in CBOR.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The original screen's flags are independent."
)]
struct StoredState {
    show_username_error: bool,
    show_password_error: bool,
    password_hidden: bool,
    progress_indicator_visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    job: Option<StoredJob>,
    last_job_id: u64,
}

fn encode(state: &LoginState) -> Result<Vec<u8>, &'static str> {
    let parts = state.parts();
    serde_cbor::to_vec(&StoredState {
        show_username_error: parts.show_username_error,
        show_password_error: parts.show_password_error,
        password_hidden: parts.password_hidden,
        progress_indicator_visible: parts.progress_indicator_visible,
        job: parts.job.map(|(phase, job)| StoredJob {
            phase: match phase {
                JobPhase::Password => StoredPhase::Password,
                JobPhase::FailureDialog => StoredPhase::FailureDialog,
                JobPhase::Guest => StoredPhase::Guest,
            },
            id: job.get(),
        }),
        last_job_id: parts.last_job_id,
    })
    .map_err(|_| INVALID_STATE)
}

fn decode(bytes: &[u8]) -> Result<LoginState, &'static str> {
    let stored: StoredState = serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?;
    LoginState::from_parts(LoginParts {
        show_username_error: stored.show_username_error,
        show_password_error: stored.show_password_error,
        password_hidden: stored.password_hidden,
        progress_indicator_visible: stored.progress_indicator_visible,
        job: stored.job.map(|job| {
            let phase = match job.phase {
                StoredPhase::Password => JobPhase::Password,
                StoredPhase::FailureDialog => JobPhase::FailureDialog,
                StoredPhase::Guest => JobPhase::Guest,
            };
            (phase, JobId::new(job.id))
        }),
        last_job_id: stored.last_job_id,
    })
    .ok_or(INVALID_STATE)
}

#[cfg(test)]
mod tests;
