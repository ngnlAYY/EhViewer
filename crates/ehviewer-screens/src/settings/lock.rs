//! The application lock: it covers the application until the user
//! authenticates.

use std::sync::Arc;

use ehviewer_domain::screen::security::{Action, Effect, State};
use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::Event;
use ehviewer_effects::request::Request;

use crate::env::Configuration;
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::view::Changes;

/// The lock's state, with the authentication it asks the platform for.
///
/// It is a [`Model`] that the application's root drives: its authentication
/// request leaves through [`Model::pump`] and the answer returns through
/// [`Model::answered`].
pub struct Lock {
    config: Arc<dyn Configuration>,
    state: State,
    title: String,
    changes: Changes,
    commands: Vec<Command>,
    next_tag: Tag,
    failed: bool,
}

impl Lock {
    /// A new lock, closed when the lock setting is on; `title` is the
    /// authentication prompt's title and `now` the platform's monotonic
    /// time in nanoseconds.
    #[must_use]
    pub fn new(context: &Context, title: String, now: i64) -> Self {
        let config = context.env.configuration();
        Self {
            state: State::new(config.flag(catalog::SECURITY), now),
            config,
            title,
            changes: context.changes.clone(),
            commands: Vec::new(),
            next_tag: 0,
            failed: false,
        }
    }

    /// Whether the lock covers the application.
    #[must_use]
    pub const fn locked(&self) -> bool {
        self.state.view().locked
    }

    /// The application resumed at `now`: the lock closes when the setting
    /// is on and the delay has passed.
    pub fn resumed(&mut self, now: i64) {
        self.act(Action::Resumed {
            security: self.config.flag(catalog::SECURITY),
            delay_minutes: self.config.number(catalog::SECURITY_DELAY),
            now,
        });
    }

    /// The application paused at `now`.
    pub fn paused(&mut self, now: i64) {
        self.act(Action::Paused { now });
    }

    /// The locked screen's window gained focus: starts an authentication.
    pub fn window_focused(&mut self) {
        self.act(Action::WindowFocused);
    }

    /// Whether an authentication failed since the last call; the application
    /// then goes to the background.
    pub fn take_failure(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }

    fn act(&mut self, action: Action) {
        for effect in self.state.update(action) {
            match effect {
                Effect::LaunchAuthentication => {
                    let tag = self.next_tag;
                    self.next_tag += 1;
                    self.commands.push(Command::Platform {
                        request: Request::Authenticate {
                            title: self.title.clone(),
                        },
                        tag,
                    });
                }
                Effect::ReportError => self.failed = true,
            }
        }
        self.changes.bump();
    }
}

impl Model for Lock {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, answer: Answer) {
        let succeeded = matches!(
            answer,
            Answer::Event(Event::Authenticated {
                succeeded: true,
                ..
            })
        );
        self.act(Action::AuthenticationFinished { succeeded });
    }
}
