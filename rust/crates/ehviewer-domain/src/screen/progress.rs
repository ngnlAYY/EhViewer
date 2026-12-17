//! The progress screen's state: the screen a gallery page link opens. It
//! checks the link's arguments, asks for the gallery's token and replaces
//! itself with the gallery, or shows why it could not.
//!
//! The screen keeps one saved string, `error`. While it is empty, an effect
//! checks the arguments and asks for the token; the effect runs when the screen
//! enters the composition and again when `error` changes. A failed request
//! sets `error` to the error's text, and a click on the shown error empties
//! it, which runs the effect again. The error shows only when its text is not
//! blank. So a request that fails with blank text leaves the spinner showing,
//! and one that fails with empty text changes nothing until the screen is
//! recreated. The caller says whether each text it sends is blank, with its
//! platform's definition, so this module need not mirror it.
//!
//! The caller owns the [`State`] and saves it with the screen's instance
//! state. It sends [`Action::Launched`] once each time the screen enters the
//! composition. A recreated screen sends [`Action::Restore`] first: the
//! request lived in the old composition, so it is gone, and `Launched`
//! checks again.

/// The token a link carries when it is broken.
const INVALID_TOKEN: &str = "invalid";

/// A text the screen may show, with whether it is blank.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Message {
    text: String,
    blank: bool,
}

impl Message {
    /// A text and whether the platform finds it blank; empty text is always
    /// blank.
    #[must_use]
    pub fn new(text: impl Into<String>, blank: bool) -> Self {
        let text = text.into();
        let blank = blank || text.is_empty();
        Self { text, blank }
    }
}

/// How a token request ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The caller has the token.
    Accepted,
    /// The request failed, with the error's text.
    Failed(Message),
    /// The job was cancelled.
    Cancelled,
}

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The caller recreated the screen from its saved state.
    Restore,
    /// The screen entered the composition, where the effect starts;
    /// `invalid` is the text an invalid link shows.
    Launched {
        /// The text an invalid link shows.
        invalid: Message,
    },
    /// The shown error was clicked; `invalid` is as for
    /// [`Action::Launched`].
    Retry {
        /// The text an invalid link shows.
        invalid: Message,
    },
    /// The token request ended.
    TokenCompleted {
        /// The job the request effect named.
        job: u64,
        /// How it ended.
        outcome: Outcome,
    },
}

/// What the screen renders.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The error to show, which a click retries; `None`, the spinner shows.
    pub error: Option<String>,
}

/// An effect the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Ask for the gallery's token for the link; report
    /// [`Action::TokenCompleted`] with `job` however it ends.
    RequestToken {
        /// The job the request starts.
        job: u64,
    },
    /// Replace the screen with the gallery, using the token `job` got.
    OpenGallery {
        /// The job that got the token.
        job: u64,
    },
}

/// The screen's state: the link, the saved error and the running request.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct State {
    gid: i64,
    token: String,
    page: i32,
    error: Message,
    /// The screen's effect started in this composition; `Restore` clears it.
    launched: bool,
    /// The running token request.
    job: Option<u64>,
    /// The last job issued; jobs count up from 1.
    last_job: u64,
}

impl State {
    /// A new screen for a link's gallery id, page token and page.
    #[must_use]
    pub fn new(gid: i64, token: impl Into<String>, page: i32) -> Self {
        Self {
            gid,
            token: token.into(),
            page,
            error: Message::new("", true),
            launched: false,
            job: None,
            last_job: 0,
        }
    }

    /// What the screen renders.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            error: self.error_shown().then(|| self.error.text.clone()),
        }
    }

    /// Applies one action and returns the effects to run, in order.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Restore => {
                self.launched = false;
                self.job = None;
                Vec::new()
            }
            Action::Launched { invalid } => {
                if self.launched {
                    Vec::new()
                } else {
                    self.launched = true;
                    self.check(invalid)
                }
            }
            Action::Retry { invalid } => {
                if self.error_shown() {
                    self.error = Message::new("", true);
                    self.check(invalid)
                } else {
                    Vec::new()
                }
            }
            Action::TokenCompleted { job, outcome } => self.completed(job, outcome),
        }
    }

    /// Whether the error shows instead of the spinner: it is not blank.
    const fn error_shown(&self) -> bool {
        !self.error.blank
    }

    /// A link without a gallery id, token or page.
    fn link_is_invalid(&self) -> bool {
        self.gid == -1 || self.token == INVALID_TOKEN || self.page == -1
    }

    /// The screen's effect: with `error` empty, an invalid link shows
    /// `invalid` and a valid one asks for the token.
    fn check(&mut self, invalid: Message) -> Vec<Effect> {
        if !self.error.text.is_empty() || self.job.is_some() {
            return Vec::new();
        }
        if self.link_is_invalid() {
            self.error = invalid;
            return Vec::new();
        }
        self.last_job += 1;
        self.job = Some(self.last_job);
        vec![Effect::RequestToken { job: self.last_job }]
    }

    /// A token request ended. A job that is not the running one changes
    /// nothing.
    fn completed(&mut self, job: u64, outcome: Outcome) -> Vec<Effect> {
        if self.job != Some(job) {
            return Vec::new();
        }
        self.job = None;
        match outcome {
            Outcome::Accepted => vec![Effect::OpenGallery { job }],
            Outcome::Failed(message) => {
                self.error = message;
                Vec::new()
            }
            Outcome::Cancelled => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
