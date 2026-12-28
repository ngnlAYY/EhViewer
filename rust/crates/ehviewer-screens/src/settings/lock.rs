//! The application lock: it covers the application until the user
//! authenticates, except where the device cannot authenticate, which it asks
//! at each resume. A query without an answer leaves the lock as it is.

use std::convert::Infallible;
use std::sync::Arc;

use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::Event;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Request;
use ehviewer_screen_rules::security::{Action, Effect, State};

use crate::base::Base;
use crate::env::Configuration;
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};

/// The lock's state, with the requests it makes of the platform: the
/// authentication, and the move of the application to the background when
/// an authentication fails.
///
/// It is a [`Model`] that the navigator drives beside the stack: its
/// requests leave through [`Model::pump`] and the answers return through
/// [`Model::answered`].
pub struct Lock {
    config: Arc<dyn Configuration>,
    effects: Arc<dyn Effects>,
    state: State,
    title: String,
    base: Base<Infallible>,
    /// The tag of the authentication under way.
    prompt: Option<Tag>,
}

impl Lock {
    /// A new lock, closed when the lock setting is on unless the device
    /// cannot authenticate; `now` is the platform's monotonic time in
    /// nanoseconds.
    #[must_use]
    pub fn new(context: &Context, now: i64) -> Self {
        let config = context.env.configuration();
        let effects = context.env.effects();
        let closed =
            config.flag(catalog::SECURITY) && effects.authentication_supported() != Some(false);
        Self {
            state: State::new(closed, now),
            config,
            effects,
            title: String::new(),
            base: Base::new(context),
            prompt: None,
        }
    }

    /// Whether the lock covers the application.
    #[must_use]
    pub const fn locked(&self) -> bool {
        self.state.view().locked
    }

    /// The application resumed at `now`: the lock closes when the setting
    /// is on and the delay has passed, and opens when the device cannot
    /// authenticate.
    pub fn resumed(&mut self, now: i64) {
        if self.effects.authentication_supported() == Some(false) {
            // An answer to a prompt still out has nothing to report.
            self.prompt = None;
            self.act(Action::Unavailable);
            return;
        }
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

    fn act(&mut self, action: Action) {
        for effect in self.state.update(action) {
            match effect {
                Effect::LaunchAuthentication => {
                    let title = self.title.clone();
                    self.prompt = Some(self.base.ask(Request::Authenticate { title }));
                }
                Effect::ReportError => {
                    self.base.ask(Request::MoveTaskToBack);
                }
            }
        }
        self.base.bump();
    }
}

impl Model for Lock {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        self.base.take_commands()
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
