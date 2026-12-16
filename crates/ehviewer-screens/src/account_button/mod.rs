//! The account button of a list screen's search bar and the image limits
//! dialog it opens.
//!
//! Signed in, a tap refreshes the account's image limits and funds and opens
//! a dialog that shows them: a spinner while they load, the failure's text, or
//! the limits with a paid reset when it costs anything. A refresh drops a
//! failed answer first and keeps a loaded one until the new one arrives. A
//! reset drops the answer, pays, and refreshes; a failed payment leaves the
//! answer dropped and shows its reason. As a guest, a tap asks to sign in and
//! then signs out, which leads to the sign-in screen. The steps are
//! `ehviewer_domain::screen::image_limits`'s.

use std::sync::Arc;

use ehviewer_domain::screen::image_limits::{Action, Effect, Plan, View as Limits, update as plan};
use ehviewer_domain::screen::shell::destination::Destination;

use crate::env::{Account, Configuration, Failure, Usage};
use crate::navigator::{Command, Context};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// What the limits dialog shows of the limits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    /// The limits load.
    Loading,
    /// The load failed.
    Failed(String),
    /// The limits loaded.
    Loaded(Limits),
}

/// The dialog the button opened.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The image limits.
    Limits,
    /// The question whether to sign in, which a guest answers with one
    /// button.
    SignIn,
}

/// What the account button shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// Whether the account is signed in; a guest's button is the sign-in
    /// prompt.
    pub signed_in: bool,
    /// The avatar's address, when the account has one.
    pub avatar: Option<String>,
    /// The dialog being shown.
    pub dialog: Option<Dialog>,
    /// What the limits dialog shows.
    pub answer: Answer,
    /// Whether the limits load again behind the answer being shown.
    pub refreshing: bool,
    /// The reason a reset failed, shown once.
    pub notice: Option<String>,
}

enum Message {
    Fetched(Result<Usage, Failure>),
    Reset(Result<(), Failure>),
    SignedOut(Result<(), Failure>),
}

/// The account button's state and work.
pub struct AccountButton {
    account: Arc<dyn Account>,
    configuration: Arc<dyn Configuration>,
    answer: Answer,
    refreshing: bool,
    dialog: Option<Dialog>,
    notice: Option<String>,
    sign_out_on_confirm: bool,
    scope: Scope<Message>,
    fetches: Slot,
    resets: Slot,
    sign_outs: Slot,
    commands: Vec<Command>,
    changes: Changes,
}

impl AccountButton {
    /// The button of the screen `context` builds.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            account: context.env.account(),
            configuration: context.env.configuration(),
            answer: Answer::Loading,
            refreshing: false,
            dialog: None,
            notice: None,
            sign_out_on_confirm: false,
            scope: Scope::new(context.env.handle()),
            fetches: Slot::default(),
            resets: Slot::default(),
            sign_outs: Slot::default(),
            commands: Vec::new(),
            changes: context.changes.clone(),
        }
    }

    /// What the button shows.
    #[must_use]
    pub fn view(&self) -> View {
        let signed_in = self.configuration.signed_in();
        View {
            signed_in,
            avatar: if signed_in {
                self.account.avatar()
            } else {
                None
            },
            dialog: self.dialog,
            answer: self.answer.clone(),
            refreshing: self.refreshing,
            notice: self.notice.clone(),
        }
    }

    /// The button was tapped.
    pub fn tapped(&mut self) {
        let action = if self.configuration.signed_in() {
            Action::Tapped
        } else {
            Action::GuestTapped
        };
        self.run(plan(action));
    }

    /// The sign-in question's button: a guest signs out, which leads to the
    /// sign-in screen.
    pub fn sign_in_confirmed(&mut self) {
        if self.dialog.take() == Some(Dialog::SignIn) && self.sign_out_on_confirm {
            self.sign_out_on_confirm = false;
            let work = self.configuration.sign_out();
            self.scope.spawn(
                &self.sign_outs,
                async move { Message::SignedOut(work.await) },
            );
        }
        self.changes.bump();
    }

    /// The reset button of the limits dialog.
    pub fn reset_tapped(&mut self) {
        if self.dialog == Some(Dialog::Limits) {
            self.run(plan(Action::ResetTapped));
        }
    }

    /// The dialog was dismissed.
    pub fn dismiss_dialog(&mut self) {
        self.dialog = None;
        self.sign_out_on_confirm = false;
        self.changes.bump();
    }

    /// The reason of a failed reset was shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    /// Takes the results that arrived and returns what the button asks for.
    pub fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            match message {
                Message::Fetched(Ok(usage)) => {
                    self.refreshing = false;
                    let fetched = plan(Action::Fetched {
                        limits: usage.limits,
                        funds: usage.funds,
                    });
                    if let Some(view) = fetched.view {
                        self.answer = Answer::Loaded(view);
                    }
                }
                Message::Fetched(Err(failure)) => {
                    self.refreshing = false;
                    self.answer = Answer::Failed(failure.message().to_owned());
                }
                Message::Reset(Ok(())) => self.refresh(),
                Message::Reset(Err(failure)) | Message::SignedOut(Err(failure)) => {
                    self.notice = Some(failure.message().to_owned());
                }
                Message::SignedOut(Ok(())) => self.commands.push(Command::Navigate {
                    destination: Destination::SignIn,
                    single_top: true,
                }),
            }
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn run(&mut self, plan: Plan) {
        for effect in plan.effects {
            match effect {
                Effect::RefreshLimits => self.refresh(),
                Effect::ShowLimits => self.dialog = Some(Dialog::Limits),
                Effect::ClearLimits => self.answer = Answer::Loading,
                Effect::FetchLimits => {
                    self.refreshing = true;
                    let work = self.account.image_limits();
                    self.scope
                        .spawn(&self.fetches, async move { Message::Fetched(work.await) });
                }
                Effect::ResetLimits => {
                    let work = self.account.reset_image_limits();
                    self.scope
                        .spawn(&self.resets, async move { Message::Reset(work.await) });
                    // The refresh that follows waits for the payment.
                    break;
                }
                Effect::ConfirmSignIn => self.dialog = Some(Dialog::SignIn),
                Effect::SignOut => self.sign_out_on_confirm = true,
            }
        }
        self.changes.bump();
    }

    fn refresh(&mut self) {
        let failed = matches!(self.answer, Answer::Failed(_));
        self.run(plan(Action::RefreshStarted { failed }));
    }
}

#[cfg(test)]
mod tests;
