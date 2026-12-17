//! The snackbar, the toast and the startup dialogs of the application root.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screen_rules::shell::snackbar::{Duration, Message};
use ehviewer_screens::root::{Dialog, Shown, Toast};

/// A snackbar to show. It is replaced when a snapshot carries another
/// `serial`; `Shell::snackbar_finished` reports how it ended.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SnackbarSnapshot {
    /// The snackbar's number, new for every snackbar.
    pub serial: u64,
    /// The text in the shell's locale.
    pub text: String,
    /// The action button's label.
    pub action: Option<String>,
    /// The snackbar has a dismiss button.
    pub dismiss_action: bool,
    /// The snackbar stays until it is dismissed or acted on.
    pub indefinite: bool,
}

/// A toast to show; `Shell::toast_shown` reports its `id`.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ToastSnapshot {
    /// The toast's number.
    pub id: u64,
    /// The text.
    pub text: String,
}

/// A dialog of the startup checks, with its texts in the shell's locale.
/// `Shell::confirm_dialog` answers the confirm button, `cancel_dialog` the
/// cancel button and `dismiss_dialog` a dismissal.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum RootDialog {
    /// The download location is not an existing directory: a warning with a
    /// confirm button that opens the download settings.
    DownloadLocation {
        /// The title.
        title: String,
        /// The explanation.
        text: String,
        /// The confirm button's label.
        confirm: String,
    },
    /// A host of the application's links is unverified: the prompt that opens
    /// the system's link settings, with a "don't show again" box
    /// (`Shell::check_app_link_box`).
    AppLinks {
        /// The title.
        title: String,
        /// The explanation.
        text: String,
        /// The confirm button's label.
        confirm: String,
        /// The box's label.
        box_label: String,
        /// The box is checked.
        checked: bool,
    },
    /// A newer release exists; the confirm button downloads and installs it.
    NewVersion {
        /// The title.
        title: String,
        /// The release's version name.
        version: String,
        /// What the release changes.
        changelog: String,
        /// The confirm button's label.
        confirm: String,
    },
}

/// The snackbar `shown` in the locale of `catalog`.
pub(super) fn snackbar(catalog: Catalog, shown: &Shown) -> SnackbarSnapshot {
    let snackbar = &shown.snackbar;
    let (text, action) = match &snackbar.message {
        Message::NoNetwork => (catalog.text(Str::NoNetwork).to_owned(), None),
        Message::UpdateFailed(reason) => (
            match catalog.format(
                Str::UpdateFailed,
                &[Arg::Text(&shown.failure.as_ref().map_or_else(
                    || reason.clone(),
                    |failure| failure.text(catalog),
                ))],
            ) {
                Ok(text) => text,
                Err(_) => catalog.text(Str::UpdateFailed).to_owned(),
            },
            None,
        ),
        Message::Tip(text) => (text.clone(), None),
        Message::MeteredNetwork => (
            catalog.text(Str::MeteredNetworkWarning).to_owned(),
            Some(Str::Settings),
        ),
        Message::ClipboardGalleryUrl => (
            catalog
                .text(Str::ClipboardGalleryUrlSnackMessage)
                .to_owned(),
            Some(Str::ClipboardGalleryUrlSnackAction),
        ),
    };
    SnackbarSnapshot {
        serial: shown.serial,
        text,
        action: action
            .filter(|_| snackbar.action)
            .map(|key| catalog.text(key).to_owned()),
        dismiss_action: snackbar.dismiss_action,
        indefinite: snackbar.duration == Duration::Indefinite,
    }
}

/// The toast `toast`.
pub(super) fn toast(toast: &Toast) -> ToastSnapshot {
    ToastSnapshot {
        id: toast.id,
        text: toast.text.clone(),
    }
}

/// The dialog `dialog` in the locale of `catalog`.
pub(super) fn dialog(catalog: Catalog, dialog: &Dialog) -> RootDialog {
    match dialog {
        Dialog::DownloadLocation => RootDialog::DownloadLocation {
            title: catalog.text(Str::Waring).to_owned(),
            text: catalog.text(Str::InvalidDownloadLocation).to_owned(),
            confirm: catalog.text(Str::OpenSettings).to_owned(),
        },
        Dialog::AppLinks { checked } => RootDialog::AppLinks {
            title: catalog.text(Str::AppLinkNotVerifiedTitle).to_owned(),
            text: catalog.text(Str::AppLinkNotVerifiedMessage).to_owned(),
            confirm: catalog.text(Str::OpenSettings).to_owned(),
            box_label: catalog.text(Str::DontShowAgain).to_owned(),
            checked: *checked,
        },
        Dialog::NewVersion(offer) => RootDialog::NewVersion {
            title: catalog.text(Str::NewVersionAvailable).to_owned(),
            version: offer.version.clone(),
            changelog: offer.changelog.clone(),
            confirm: catalog.text(Str::Download).to_owned(),
        },
    }
}
