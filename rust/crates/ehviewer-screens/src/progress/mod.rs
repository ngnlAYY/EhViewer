//! The progress screen's model: the screen a link to a page of a gallery opens.
//!
//! It asks the site for the gallery's token through [`Details`], then replaces
//! itself with the gallery's detail screen, or shows why it could not. The
//! decisions are `ehviewer_domain::screen::progress`'s: it checks the link,
//! runs one token request at a time and keeps the error text across a restart.

use std::sync::Arc;

use ehviewer_domain::screen::progress::{Action, Effect, Message as Text, Outcome, State};
use ehviewer_domain::screen::shell::destination::Destination;

use crate::env::{Details, Failure};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// The text of the error a broken link shows; the renderer translates it.
pub const INVALID_LINK: &str = "invalid_link";

/// Why the screen cannot open the gallery.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Problem {
    /// The link has no gallery, token or page.
    InvalidLink,
    /// The token request failed with this failure.
    Failed(Failure),
}

/// What the screen shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The error a tap retries; `None` shows the spinner.
    pub error: Option<Problem>,
}

struct Token {
    job: u64,
    result: Result<String, Failure>,
}

/// The model of the progress screen.
pub struct ProgressModel {
    details: Arc<dyn Details>,
    gallery_id: i64,
    page_token: String,
    page: i32,
    state: State,
    failure: Option<Failure>,
    scope: Scope<Token>,
    requests: Slot,
    commands: Vec<Command>,
    changes: Changes,
}

impl ProgressModel {
    /// The screen of the link to the page `page` (from zero) of gallery
    /// `gallery_id` with the page token `page_token`, restored from `saved` after
    /// a restart, and its first request.
    #[must_use]
    pub fn new(
        context: &Context,
        gallery_id: i64,
        page_token: &str,
        page: i32,
        saved: Option<&Saved>,
    ) -> Self {
        let state = match saved {
            Some(Saved::Progress(state)) => {
                let mut state = state.clone();
                let _ = state.update(Action::Restore);
                state
            }
            _ => State::new(gallery_id, page_token, page),
        };
        let mut model = Self {
            details: context.env.details(),
            gallery_id,
            page_token: page_token.to_owned(),
            page,
            state,
            failure: None,
            scope: Scope::new(context.env.handle()),
            requests: Slot::default(),
            commands: Vec::new(),
            changes: context.changes.clone(),
        };
        let effects = model.state.update(Action::Launched { invalid: invalid() });
        model.run(effects);
        model
    }

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            error: self.state.view().error.map(|text| {
                if text == INVALID_LINK {
                    Problem::InvalidLink
                } else {
                    Problem::Failed(self.failure.clone().unwrap_or_else(|| Failure::new(text)))
                }
            }),
        }
    }

    /// The shown error was tapped: asks again.
    pub fn retry(&mut self) {
        let effects = self.state.update(Action::Retry { invalid: invalid() });
        self.run(effects);
        self.changes.bump();
    }

    fn run(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::RequestToken { job } => {
                    let work = self.details.gallery_token(
                        self.gallery_id,
                        self.page_token.clone(),
                        self.page,
                    );
                    self.scope.spawn(&self.requests, async move {
                        Token {
                            job,
                            result: work.await,
                        }
                    });
                }
                Effect::OpenGallery { .. } => {}
            }
        }
    }
}

fn invalid() -> Text {
    Text::new(INVALID_LINK, false)
}

impl Model for ProgressModel {
    fn saved(&self) -> Saved {
        Saved::Progress(self.state.clone())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(Token { job, result }) = self.scope.try_next() {
            let outcome = match &result {
                Ok(_) => Outcome::Accepted,
                Err(failure) => {
                    self.failure = Some(failure.clone());
                    let text = failure.to_string();
                    let blank = text.trim().is_empty();
                    Outcome::Failed(Text::new(text, blank))
                }
            };
            for effect in self.state.update(Action::TokenCompleted { job, outcome }) {
                if let (Effect::OpenGallery { .. }, Ok(token)) = (effect, &result) {
                    self.commands.push(Command::Pop);
                    self.commands.push(Command::Navigate {
                        destination: Destination::GalleryDetail {
                            gid: self.gallery_id,
                            token: token.clone(),
                            page: self.page,
                        },
                        single_top: false,
                    });
                }
            }
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}

#[cfg(test)]
mod tests;
