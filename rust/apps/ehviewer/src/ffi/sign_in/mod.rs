//! The surface of the sign-in screen: the handle of its entry.

use std::sync::Arc;

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::env::Failure;
use ehviewer_screens::sign_in::{SignInModel, View};
use ehviewer_signin::state::PasswordIcon as Icon;

use super::access::{Access, text};
use super::shell::Shell;

/// The trailing icon of the password field.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum PasswordIcon {
    /// The non-clickable error icon, which replaces the visibility toggle.
    ErrorInfo,
    /// The toggle that shows the password.
    Visibility,
    /// The toggle that hides the password.
    VisibilityOff,
}

impl From<Icon> for PasswordIcon {
    fn from(icon: Icon) -> Self {
        match icon {
            Icon::ErrorInfo => Self::ErrorInfo,
            Icon::Visibility => Self::Visibility,
            Icon::VisibilityOff => Self::VisibilityOff,
        }
    }
}

/// The texts of the screen in the snapshot's locale.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SignInTexts {
    /// The username field's label.
    pub username: String,
    /// The password field's label.
    pub password: String,
    /// The supporting text of an empty username.
    pub username_error: String,
    /// The supporting text of an empty password.
    pub password_error: String,
    /// The first paragraph of the notice.
    pub warning: String,
    /// The second paragraph of the notice.
    pub warning_second: String,
    /// The registration button.
    pub registration: String,
    /// The sign-in button.
    pub sign_in: String,
    /// The button that signs in through the site's page.
    pub web_view: String,
    /// The guest-mode button.
    pub guest: String,
}

/// The dialog that explains a failed sign-in.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SignInDialog {
    /// The dialog's title.
    pub title: String,
    /// The failure's text and, unless the server's certificate was refused, a
    /// line feed and the hint to sign in through the `WebView`.
    pub message: String,
    /// The text of the only button.
    pub confirm: String,
}

/// What the sign-in screen shows.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The flags are the form's independent presentation values."
)]
pub struct SignInSnapshot {
    /// The texts.
    pub texts: SignInTexts,
    /// The username field shows its error.
    pub show_username_error: bool,
    /// The password field shows its error.
    pub show_password_error: bool,
    /// The password reveals only the last typed character.
    pub password_hidden: bool,
    /// The password field's trailing icon.
    pub password_icon: PasswordIcon,
    /// The spinner shows.
    pub progress_visible: bool,
    /// The failure dialog, while one shows.
    pub dialog: Option<SignInDialog>,
    /// How many times the screen asked to clear the focus.
    pub focus_clears: u64,
    /// The message to show once: the registration page's link that no
    /// application takes.
    pub notice: Option<String>,
}

fn texts(catalog: Catalog) -> SignInTexts {
    SignInTexts {
        username: text(catalog, Str::Username),
        password: text(catalog, Str::Password),
        username_error: text(catalog, Str::ErrorUsernameCannotEmpty),
        password_error: text(catalog, Str::ErrorPasswordCannotEmpty),
        warning: text(catalog, Str::AppWaring),
        warning_second: text(catalog, Str::AppWaring2),
        registration: text(catalog, Str::Register),
        sign_in: text(catalog, Str::SignIn),
        web_view: text(catalog, Str::SignInViaWebview),
        guest: text(catalog, Str::GuestMode),
    }
}

/// The failure's text and, unless the server's certificate was refused, a line
/// feed and the hint to sign in through the `WebView`.
fn dialog_message(failure: &Failure, catalog: Catalog) -> String {
    let message = failure.text(catalog);
    if failure.key() == Some(Str::ErrorCertificateRefused) {
        return message;
    }
    let hint = catalog
        .format(
            Str::SignInFailedTip,
            &[Arg::Text(catalog.text(Str::SignInViaWebview))],
        )
        .unwrap_or_default();
    format!("{message}\n{hint}")
}

fn snapshot_of(view: &View, catalog: Catalog) -> SignInSnapshot {
    let form = view.form;
    SignInSnapshot {
        texts: texts(catalog),
        show_username_error: form.show_username_error,
        show_password_error: form.show_password_error,
        password_hidden: form.password_hidden,
        password_icon: form.password_icon.into(),
        progress_visible: form.progress_indicator_visible,
        dialog: view.dialog.as_ref().map(|dialog| SignInDialog {
            title: text(catalog, Str::SignInFailed),
            message: dialog_message(&dialog.failure, catalog),
            confirm: text(catalog, Str::GetIt),
        }),
        focus_clears: view.focus_clears,
        notice: view.notice.as_ref().map(|failure| failure.text(catalog)),
    }
}

/// The handle of a sign-in screen's entry. The text of the two fields goes
/// to the model through [`set_username`](Self::set_username) and
/// [`set_password`](Self::set_password); no snapshot holds it.
#[derive(uniffi::Object)]
pub struct SignInScreen {
    access: Access,
}

impl SignInScreen {
    fn write(&self, input: impl FnOnce(&mut SignInModel)) {
        let _ = self.access.write::<SignInModel, _>(input);
    }
}

#[uniffi::export]
impl SignInScreen {
    /// The handle of the sign-in screen at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<SignInSnapshot> {
        self.access
            .snapshot_with(|model: &SignInModel, catalog, _| snapshot_of(&model.view(), catalog))
    }

    /// The username field's text changed.
    pub fn set_username(&self, text: String) {
        self.write(|model| model.set_username(text));
    }

    /// The password field's text changed.
    pub fn set_password(&self, text: String) {
        self.write(|model| model.set_password(text));
    }

    /// The sign-in button or the keyboard's action.
    pub fn submit(&self) {
        self.write(SignInModel::submit);
    }

    /// The guest-mode button.
    pub fn enter_guest(&self) {
        self.write(SignInModel::enter_guest);
    }

    /// The password's visibility button.
    pub fn toggle_password_visibility(&self) {
        self.write(SignInModel::toggle_password_visibility);
    }

    /// The registration button.
    pub fn open_registration(&self) {
        self.write(SignInModel::open_registration);
    }

    /// The button that signs in through the site's page.
    pub fn open_web_view(&self) {
        self.write(SignInModel::open_web_view);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(SignInModel::dismiss_notice);
    }

    /// The failure dialog's button.
    pub fn dismiss_failure(&self) {
        self.write(SignInModel::dismiss_failure);
    }
}

#[cfg(test)]
mod tests;
