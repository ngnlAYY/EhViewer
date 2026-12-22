//! The sign-in screen's model: the password form, guest mode and the links
//! of the sign-in page.
//!
//! [`SignInModel`] wraps `ehviewer_signin::state::LoginState`, which decides
//! what each input does, and runs the work its effects ask for. The model owns
//! the text of the two fields while the screen is on the stack. The text is
//! sent to the session only when a sign-in starts; it is never saved, logged
//! or shown in `Debug` output.
//!
//! - **Password sign-in.** `submit` checks the fields' emptiness and, when
//!   both have text, signs in through the host's `Account` and completes the
//!   session's sign-in. An accepted sign-in leaves the spinner on for the
//!   navigation that follows, which the application root owns; a superseded one
//!   hides it; a failed one hides it and shows a [`FailureDialog`] with the
//!   failure's text until `dismiss_failure`.
//! - **Guest mode.** `enter_guest` selects anonymous browsing and is busy
//!   until the session answers. An accepted sign-in and guest mode ask the
//!   navigator to lift the sign-in gate (`Command::SignedIn`).
//! - **Links.** `open_registration` asks the platform to open the site's
//!   registration page; `open_web_view` goes to the `WebView` sign-in screen.
//!
//! The view data of one frame is [`View`]. The model keeps the screen's flags
//! across a restart (`Saved::SignIn`), not its job, its dialog or its fields.

use std::fmt;
use std::sync::Arc;

use ehviewer_domain::destination::Destination;
use ehviewer_effects::request::Request;
use ehviewer_signin::state::{
    FieldEmptiness, JobId, LoginAction, LoginEffect, LoginState, LoginView, SignInOutcome,
};

use crate::base::{Base, no_browser};
use crate::env::{Account, Failure};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;

/// The site's registration page.
pub const REGISTRATION_URL: &str = "https://forums.e-hentai.org/index.php?act=Reg&CODE=00";

/// The dialog that explains a failed sign-in. The renderer shows its title,
/// the failure's text, a hint to sign in through the `WebView` and one button
/// that calls [`SignInModel::dismiss_failure`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailureDialog {
    /// The failure, shown as its text.
    pub failure: Failure,
}

/// What the sign-in screen shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The form's flags: errors, the password's visibility, the spinner and
    /// whether an input is being worked on.
    pub form: LoginView,
    /// The failure dialog, while one is showing.
    pub dialog: Option<FailureDialog>,
    /// How many times the screen asked to clear the focus; the renderer clears
    /// it when the number changes.
    pub focus_clears: u64,
    /// The message to show: the registration page's link that no application
    /// takes.
    pub notice: Option<Failure>,
}

enum Message {
    SignedIn {
        job: JobId,
        result: Result<bool, Failure>,
    },
    Guest {
        job: JobId,
        result: Result<(), Failure>,
    },
}

/// The model of the sign-in screen.
pub struct SignInModel {
    base: Base<Message>,
    account: Arc<dyn Account>,
    state: LoginState,
    username: String,
    password: String,
    failure: Option<Failure>,
    dialog: Option<(JobId, Failure)>,
    focus_clears: u64,
    notice: Option<Failure>,
    slot: Slot,
}

impl fmt::Debug for SignInModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignInModel")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl SignInModel {
    /// The model of a screen that starts, or that restarts with `saved`: the
    /// flags are kept, the job is dropped.
    #[must_use]
    pub fn new(context: &Context, saved: Option<&Saved>) -> Self {
        let state = match saved {
            Some(Saved::SignIn(parts)) => {
                LoginState::from_parts(*parts).map(|state| state.restored())
            }
            _ => None,
        };
        Self {
            base: Base::new(context),
            account: context.env.account(),
            state: state.unwrap_or_default(),
            username: String::new(),
            password: String::new(),
            failure: None,
            dialog: None,
            focus_clears: 0,
            notice: None,
            slot: Slot::default(),
        }
    }

    /// What the screen shows now.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            form: self.state.view(),
            dialog: self.dialog.as_ref().map(|(_, failure)| FailureDialog {
                failure: failure.clone(),
            }),
            focus_clears: self.focus_clears,
            notice: self.notice.clone(),
        }
    }

    /// The text of the username field.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// The text of the password field.
    #[must_use]
    pub fn password(&self) -> &str {
        &self.password
    }

    /// Replaces the username field's text.
    pub fn set_username(&mut self, text: String) {
        self.username = text;
        self.edited();
    }

    /// Replaces the password field's text.
    pub fn set_password(&mut self, text: String) {
        self.password = text;
        self.edited();
    }

    /// The sign-in button or the keyboard's action: checks the fields and
    /// starts the sign-in when both have text.
    pub fn submit(&mut self) {
        let fields = FieldEmptiness {
            username_empty: self.username.is_empty(),
            password_empty: self.password.is_empty(),
        };
        self.apply(LoginAction::Submit(fields));
    }

    /// The guest-mode button.
    pub fn enter_guest(&mut self) {
        self.apply(LoginAction::EnterGuest);
    }

    /// The password's visibility button.
    pub fn toggle_password_visibility(&mut self) {
        self.apply(LoginAction::TogglePasswordVisibility);
    }

    /// The registration button.
    pub fn open_registration(&mut self) {
        self.apply(LoginAction::OpenRegistration);
    }

    /// The button that signs in through the site's own page.
    pub fn open_web_view(&mut self) {
        self.apply(LoginAction::OpenWebView);
    }

    /// The failure dialog's button.
    pub fn dismiss_failure(&mut self) {
        if let Some((job, _)) = self.dialog.take() {
            self.apply(LoginAction::FailureDialogCompleted { job });
        }
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }

    fn edited(&mut self) {
        self.apply(LoginAction::FieldsEdited);
    }

    fn apply(&mut self, action: LoginAction) {
        let effects = self.state.apply(action);
        self.run(effects);
        self.base.bump();
    }

    fn run(&mut self, effects: Vec<LoginEffect>) {
        for effect in effects {
            match effect {
                LoginEffect::ClearFocus => self.focus_clears += 1,
                // The form's view carries the spinner.
                LoginEffect::SetProgressIndicatorVisible(_) => {}
                LoginEffect::RequestPasswordSignIn(job) => {
                    let account = Arc::clone(&self.account);
                    let (username, password) = (self.username.clone(), self.password.clone());
                    self.base.spawn(&self.slot, async move {
                        let result = account.sign_in(username, password).await;
                        Message::SignedIn { job, result }
                    });
                }
                LoginEffect::RequestGuest(job) => {
                    let account = Arc::clone(&self.account);
                    self.base.spawn(&self.slot, async move {
                        let result = account.enter_guest().await;
                        Message::Guest { job, result }
                    });
                }
                LoginEffect::ShowSignInFailure(job) => {
                    self.dialog = self.failure.take().map(|failure| (job, failure));
                }
                LoginEffect::OpenRegistration => {
                    self.base.ask(Request::OpenUrl(REGISTRATION_URL.to_owned()));
                }
                LoginEffect::NavigateWebViewSignIn => {
                    self.base.navigate(Destination::WebViewSignIn);
                }
            }
        }
    }

    fn finished(&mut self, message: Message) {
        match message {
            Message::SignedIn { job, result } => {
                let outcome = match result {
                    Ok(true) => {
                        self.base.command(Command::SignedIn);
                        SignInOutcome::Accepted
                    }
                    Ok(false) => SignInOutcome::Obsolete,
                    Err(failure) => {
                        log::warn!("Password sign-in failed");
                        self.failure = Some(failure);
                        SignInOutcome::Failed
                    }
                };
                self.apply(LoginAction::SignInCompleted { job, outcome });
            }
            Message::Guest { job, result } => {
                if result.is_err() {
                    log::warn!("Guest mode failed");
                } else {
                    self.base.command(Command::SignedIn);
                }
                self.apply(LoginAction::GuestCompleted { job });
            }
        }
    }
}

impl Model for SignInModel {
    fn saved(&self) -> Saved {
        Saved::SignIn(self.state.parts())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            self.finished(message);
        }
        self.base.take_commands()
    }

    fn answered(&mut self, _tag: Tag, answer: Answer) {
        if let Some(failure) = no_browser(&answer) {
            self.notice = Some(failure);
            self.base.bump();
        }
    }
}

#[cfg(test)]
mod tests;
