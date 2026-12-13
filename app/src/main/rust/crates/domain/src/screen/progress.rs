//! The progress screen's state: the original `ProgressScreen.kt`, which a
//! gallery page link opens. It checks the link's arguments, asks for the
//! gallery's token and replaces itself with the gallery, or shows why it
//! could not.
//!
//! The original keeps one saved string, `error`. While it is empty, an effect
//! checks the arguments and asks for the token; the effect runs when the screen
//! enters the composition and again when `error` changes. A failed request
//! sets `error` to the error's text, and a click on the shown error empties
//! it, which runs the effect again. The error shows only when its text is not
//! blank. So a request that fails with blank text leaves the spinner showing,
//! and one that fails with empty text changes nothing until the screen is
//! recreated. Android says whether each text it sends is blank, as Kotlin
//! defines it, so Rust need not mirror `isBlank`.
//!
//! Android keeps the state between calls as opaque bytes, saved with the
//! screen's instance state. Android sends `launched` once each time the
//! screen enters the composition. A recreated screen sends `restore` first:
//! the request lived in the old composition, so it is gone, and `launched`
//! checks again.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "progressScreen";
/// The largest request accepted, in CBOR bytes: an error's text and the
/// state, which holds the shown text and the link's token.
pub const MAX_REQUEST_BYTES: usize = 256 * 1024;
const INVALID_REQUEST: &str = "Invalid progress screen request";
const INVALID_STATE: &str = "Invalid progress screen state";
/// The token the original treats as a broken link.
const INVALID_TOKEN: &str = "invalid";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressScreenAction {
    /// A new screen for a link: needs `gid`, `token` and `page`; the only
    /// action without a state.
    Start,
    /// Android recreated the screen from its saved state.
    Restore,
    /// The screen entered the composition, where the original's effect
    /// starts: needs `message`, the text an invalid link shows.
    Launched,
    /// The shown error was clicked: needs `message`, as for `launched`.
    Retry,
    /// The token request ended: needs `job` and `outcome`, and `message`
    /// when it failed.
    TokenCompleted,
}

/// How a token request ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressScreenOutcome {
    /// Android has the token.
    Accepted,
    /// The request failed; `message` is the error's text.
    Failed,
    /// The job was cancelled.
    Cancelled,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: ProgressScreenAction,
    /// `start`: the link's gallery id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gid: Option<i64>,
    /// `start`: the link's page token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// `start`: the link's page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<i32>,
    /// The text an invalid link shows, or a failed request's error text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// `message` is blank, as Kotlin's `isBlank` says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub message_blank: bool,
    /// `tokenCompleted`: the job the request effect named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<u64>,
    /// `tokenCompleted`: how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ProgressScreenOutcome>,
}

/// What Compose renders.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressScreenView {
    /// The error to show, which a click retries; absent, the spinner shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressScreenEffectKind {
    /// Ask for the gallery's token for the link; report `tokenCompleted` with
    /// `job` however it ends.
    RequestToken,
    /// Replace the screen with the gallery, using the token `job` got.
    OpenGallery,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressScreenEffect {
    /// What to run.
    pub kind: ProgressScreenEffectKind,
    /// The job the effect starts or uses.
    pub job: u64,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: ProgressScreenView,
    /// What Android runs, in order.
    pub effects: Vec<ProgressScreenEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &ProgressScreenRequest) -> ApiEnvelope<ProgressScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

/// The original's saved `error`, with whether it shows.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorText {
    text: String,
    /// Not blank, so the error shows instead of the spinner.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    shown: bool,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressState {
    gid: i64,
    token: String,
    page: i32,
    error: ErrorText,
    /// The screen's effect started in this composition; `restore` clears it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    launched: bool,
    /// The running token request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    job: Option<u64>,
    /// The last job issued; jobs count up from 1.
    last_job: u64,
}

impl ProgressState {
    /// The original's checks: a link without a gallery id, token or page.
    fn link_is_invalid(&self) -> bool {
        self.gid == -1 || self.token == INVALID_TOKEN || self.page == -1
    }

    /// The original's effect: with `error` empty, an invalid link shows
    /// `invalid` and a valid one asks for the token.
    fn check(&mut self, invalid: ErrorText) -> Vec<ProgressScreenEffect> {
        if !self.error.text.is_empty() || self.job.is_some() {
            return Vec::new();
        }
        if self.link_is_invalid() {
            self.error = invalid;
            return Vec::new();
        }
        self.last_job += 1;
        self.job = Some(self.last_job);
        vec![ProgressScreenEffect {
            kind: ProgressScreenEffectKind::RequestToken,
            job: self.last_job,
        }]
    }

    fn view(&self) -> ProgressScreenView {
        ProgressScreenView {
            error: self.error.shown.then(|| self.error.text.clone()),
        }
    }
}

fn plan(request: &ProgressScreenRequest) -> Result<ProgressScreenPlan, &'static str> {
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (ProgressScreenAction::Start, None) => ProgressState {
            gid: request.gid.ok_or(INVALID_REQUEST)?,
            token: request.token.clone().ok_or(INVALID_REQUEST)?,
            page: request.page.ok_or(INVALID_REQUEST)?,
            error: ErrorText::default(),
            launched: false,
            job: None,
            last_job: 0,
        },
        (ProgressScreenAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => decode(bytes)?,
    };
    let effects = match request.action {
        ProgressScreenAction::Start => Vec::new(),
        ProgressScreenAction::Restore => {
            state.launched = false;
            state.job = None;
            Vec::new()
        }
        ProgressScreenAction::Launched => {
            if state.launched {
                Vec::new()
            } else {
                state.launched = true;
                state.check(message(request)?)
            }
        }
        ProgressScreenAction::Retry => {
            if state.error.shown {
                state.error = ErrorText::default();
                state.check(message(request)?)
            } else {
                Vec::new()
            }
        }
        ProgressScreenAction::TokenCompleted => completed(&mut state, request)?,
    };
    Ok(ProgressScreenPlan {
        state: ByteBuf::from(serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?),
        view: state.view(),
        effects,
    })
}

/// The request's text, which shows unless it is blank.
fn message(request: &ProgressScreenRequest) -> Result<ErrorText, &'static str> {
    Ok(ErrorText {
        text: request.message.clone().ok_or(INVALID_REQUEST)?,
        shown: !request.message_blank,
    })
}

/// A token request ended. A job that is not the running one changes nothing.
fn completed(
    state: &mut ProgressState,
    request: &ProgressScreenRequest,
) -> Result<Vec<ProgressScreenEffect>, &'static str> {
    let job = request.job.ok_or(INVALID_REQUEST)?;
    let outcome = request.outcome.ok_or(INVALID_REQUEST)?;
    if state.job != Some(job) {
        return Ok(Vec::new());
    }
    state.job = None;
    Ok(match outcome {
        ProgressScreenOutcome::Accepted => vec![ProgressScreenEffect {
            kind: ProgressScreenEffectKind::OpenGallery,
            job,
        }],
        ProgressScreenOutcome::Failed => {
            state.error = message(request)?;
            Vec::new()
        }
        ProgressScreenOutcome::Cancelled => Vec::new(),
    })
}

/// Whether the request carries exactly the fields its action reads, and its
/// text, if any, is well formed: blank text says so, and empty text is blank.
fn carries_only_its_fields(request: &ProgressScreenRequest) -> bool {
    let link = [
        request.gid.is_some(),
        request.token.is_some(),
        request.page.is_some(),
    ];
    let text = match (request.message.as_deref(), request.message_blank) {
        (None, false) => false,
        (Some(text), blank) if blank || !text.is_empty() => true,
        _ => return false,
    };
    let completion = (request.job.is_some(), request.outcome);
    match request.action {
        ProgressScreenAction::Start => link == [true; 3] && completion == (false, None) && !text,
        ProgressScreenAction::Restore => link == [false; 3] && completion == (false, None) && !text,
        ProgressScreenAction::Launched | ProgressScreenAction::Retry => {
            link == [false; 3] && completion == (false, None) && text
        }
        ProgressScreenAction::TokenCompleted => {
            link == [false; 3]
                && match completion {
                    (true, Some(ProgressScreenOutcome::Failed)) => text,
                    (true, Some(_)) => !text,
                    _ => false,
                }
        }
    }
}

fn decode(bytes: &[u8]) -> Result<ProgressState, &'static str> {
    let state: ProgressState = serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?;
    let job_issued = state
        .job
        .is_none_or(|job| job != 0 && job <= state.last_job);
    let shown_has_text = !state.error.shown || !state.error.text.is_empty();
    if job_issued && shown_has_text {
        Ok(state)
    } else {
        Err(INVALID_STATE)
    }
}

#[cfg(test)]
mod tests;
