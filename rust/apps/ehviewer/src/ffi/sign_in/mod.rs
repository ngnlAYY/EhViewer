//! The surface of the sign-in screen: the handle of its entry.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::sign_in::{SignInModel, View};
use ehviewer_signin::state::PasswordIcon as Icon;

use super::access::Access;

/// The trailing icon of the password field.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum PasswordIcon {
    /// The non-clickable error icon, which replaces the visibility toggle.
    ErrorInfo,
    /// The toggle that shows the password; the password reveals only the last
    /// typed character.
    Visibility,
    /// The toggle that hides the password; the password is shown.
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
    /// The failure's text, a line feed and the hint to sign in through the
    /// `WebView`.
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
    /// A sign-in or guest request suppresses another submission.
    pub busy: bool,
    /// The failure dialog, while one shows.
    pub dialog: Option<SignInDialog>,
    /// How many times the screen asked to clear the focus.
    pub focus_clears: u64,
}

fn texts(catalog: Catalog) -> SignInTexts {
    SignInTexts {
        username: catalog.text(Str::Username).to_owned(),
        password: catalog.text(Str::Password).to_owned(),
        username_error: catalog.text(Str::ErrorUsernameCannotEmpty).to_owned(),
        password_error: catalog.text(Str::ErrorPasswordCannotEmpty).to_owned(),
        warning: catalog.text(Str::AppWaring).to_owned(),
        warning_second: catalog.text(Str::AppWaring2).to_owned(),
        registration: catalog.text(Str::Register).to_owned(),
        sign_in: catalog.text(Str::SignIn).to_owned(),
        web_view: catalog.text(Str::SignInViaWebview).to_owned(),
        guest: catalog.text(Str::GuestMode).to_owned(),
    }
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
        busy: form.busy,
        dialog: view.dialog.as_ref().map(|dialog| {
            let hint = catalog
                .format(
                    Str::SignInFailedTip,
                    &[Arg::Text(catalog.text(Str::SignInViaWebview))],
                )
                .unwrap_or_default();
            SignInDialog {
                title: catalog.text(Str::SignInFailed).to_owned(),
                message: format!("{}\n{hint}", dialog.failure.text(catalog)),
                confirm: catalog.text(Str::GetIt).to_owned(),
            }
        }),
        focus_clears: view.focus_clears,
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
    pub(super) const fn new(access: Access) -> Self {
        Self { access }
    }

    fn write(&self, input: impl FnOnce(&mut SignInModel)) {
        let _ = self.access.write::<SignInModel, _>(input);
    }
}

#[uniffi::export]
impl SignInScreen {
    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<SignInSnapshot> {
        let catalog = self.access.catalog();
        self.access
            .read::<SignInModel, _>(|model| snapshot_of(&model.view(), catalog))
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

    /// The failure dialog's button.
    pub fn dismiss_failure(&self) {
        self.write(SignInModel::dismiss_failure);
    }
}

#[cfg(test)]
mod tests;
