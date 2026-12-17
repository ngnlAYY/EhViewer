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

/// The lock's state, with the requests it makes of the platform: the
/// authentication, and the move of the application to the background when
/// an authentication fails.
///
/// It is a [`Model`] that the navigator drives beside the stack: its
/// requests leave through [`Model::pump`] and the answers return through
/// [`Model::answered`].
pub struct Lock {
    config: Arc<dyn Configuration>,
    state: State,
    title: String,
    changes: Changes,
    commands: Vec<Command>,
    next_tag: Tag,
    /// The tag of the authentication under way.
    prompt: Option<Tag>,
}

impl Lock {
    /// A new lock, closed when the lock setting is on; `now` is the
    /// platform's monotonic time in nanoseconds.
    #[must_use]
    pub fn new(context: &Context, now: i64) -> Self {
        let config = context.env.configuration();
        Self {
            state: State::new(config.flag(catalog::SECURITY), now),
            config,
            title: String::new(),
            changes: context.changes.clone(),
            commands: Vec::new(),
            next_tag: 0,
            prompt: None,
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

    /// The locked screen's window gained focus: starts an authentication
    /// whose prompt is titled `title`.
    pub fn window_focused(&mut self, title: String) {
        self.title = title;
        self.act(Action::WindowFocused);
    }

    fn request(&mut self, request: Request) -> Tag {
        let tag = self.next_tag;
        self.next_tag += 1;
        self.commands.push(Command::Platform { request, tag });
        tag
    }

    fn act(&mut self, action: Action) {
        for effect in self.state.update(action) {
            match effect {
                Effect::LaunchAuthentication => {
                    let title = self.title.clone();
                    self.prompt = Some(self.request(Request::Authenticate { title }));
                }
                Effect::ReportError => {
                    self.request(Request::MoveTaskToBack);
                }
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

    fn answered(&mut self, tag: Tag, answer: Answer) {
        if self.prompt != Some(tag) {
            return;
        }
        self.prompt = None;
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
