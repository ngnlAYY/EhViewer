//! The startup checks and the dialogs they open.
//!
//! After the content is first composed the shell checks, one after another:
//! the download location, the app-link verification and the update. A check
//! that fails or whose dialog is dismissed lets the next one run. One dialog
//! shows at a time: a new dialog replaces the one on screen, and the replaced
//! dialog's flow ends as if it were dismissed.

use super::snackbar::{Message, Owner, Snackbar};
use super::{Effect, State};
use ehviewer_domain::destination::Destination;

/// Where the startup checks are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Phase {
    /// The checks have not begun.
    Idle,
    /// The download location is being checked.
    DownloadLocation,
    /// The download-location dialog shows.
    DownloadLocationDialog,
    /// The app-link verification is being read.
    AppLinks,
    /// The app-link dialog shows.
    AppLinkDialog,
    /// The app-link settings are opening.
    AppLinkSettings,
    /// The update is being checked.
    Update,
    /// The update offer shows.
    UpdateOffer,
    /// The checks ended.
    Finished,
}

/// The dialog on screen. The caller shows it from the state and reports how
/// it ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The invalid-download-location warning, which has a confirm button only.
    DownloadLocation,
    /// The unverified-app-links prompt and its "don't show again" box; report
    /// `AppLinkBoxChecked`, `DialogConfirmed`, `DialogCancelPressed` or
    /// `DialogDismissed`.
    AppLink {
        /// The box is checked.
        checked: bool,
    },
    /// The text dialog for a URL that cannot be parsed.
    UrlText,
    /// The update offer; report `DialogConfirmed` or `DialogDismissed`.
    NewVersion,
}

impl State {
    /// Begins the checks.
    pub(super) fn begin_startup<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        if self.config.benchmark {
            self.startup = Phase::Finished;
        } else {
            self.startup = Phase::DownloadLocation;
            effects.push(Effect::CheckDownloadLocation);
        }
    }

    /// Shows `dialog`, ending the flow of the dialog it replaces.
    pub(super) fn open_dialog<L>(&mut self, dialog: Dialog, effects: &mut Vec<Effect<L>>) {
        if let Some(replaced) = self.dialog.take() {
            self.dialog_ended(replaced, effects);
        }
        self.dialog = Some(dialog);
    }

    /// The dialog `ended` without an answer: dismissed or replaced. A URL text
    /// dialog that ends unanswered stops the intent collector; queued intents
    /// wait.
    pub(super) fn dialog_ended<L>(&mut self, ended: Dialog, effects: &mut Vec<Effect<L>>) {
        match ended {
            Dialog::DownloadLocation => self.after_download_location(effects),
            Dialog::AppLink { .. } => self.after_app_links(effects),
            Dialog::UrlText => {
                self.collecting = false;
                self.intent_wait = None;
            }
            Dialog::NewVersion => self.startup = Phase::Finished,
        }
    }

    /// The download location was checked.
    pub(super) fn download_location_checked<L>(
        &mut self,
        valid: bool,
        effects: &mut Vec<Effect<L>>,
    ) {
        if self.startup != Phase::DownloadLocation {
            return;
        }
        if valid {
            self.after_download_location(effects);
        } else {
            self.startup = Phase::DownloadLocationDialog;
            self.open_dialog(Dialog::DownloadLocation, effects);
        }
    }

    fn after_download_location<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        if self.config.platform.at_least_s && !self.config.app_link_verify_tip_shown {
            self.startup = Phase::AppLinks;
            effects.push(Effect::ReadAppLinks);
        } else {
            self.after_app_links(effects);
        }
    }

    /// The app-link verification was read: `has_unverified` is `None` when
    /// the platform reports no state.
    pub(super) fn app_links_read<L>(
        &mut self,
        has_unverified: Option<bool>,
        effects: &mut Vec<Effect<L>>,
    ) {
        if self.startup != Phase::AppLinks {
            return;
        }
        if has_unverified == Some(true) {
            self.startup = Phase::AppLinkDialog;
            self.open_dialog(Dialog::AppLink { checked: false }, effects);
        } else {
            self.after_app_links(effects);
        }
    }

    /// The confirm button of the dialog on screen was pressed.
    pub(super) fn dialog_confirmed<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        match self.dialog {
            Some(Dialog::DownloadLocation) => {
                self.dialog = None;
                effects.push(Effect::Navigate {
                    destination: Destination::DownloadSettings,
                    single_top: false,
                });
                self.after_download_location(effects);
            }
            Some(Dialog::AppLink { checked }) => {
                self.dialog = None;
                if checked {
                    effects.push(Effect::StoreAppLinkVerifyTip);
                }
                self.startup = Phase::AppLinkSettings;
                effects.push(Effect::OpenAppLinkSettings);
            }
            Some(Dialog::NewVersion) => {
                self.dialog = None;
                effects.push(Effect::InstallNewVersion);
            }
            _ => {}
        }
    }

    /// The cancel button of the dialog on screen was pressed.
    pub(super) fn dialog_cancel_pressed<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        if let Some(Dialog::AppLink { checked }) = self.dialog {
            self.dialog = None;
            if checked {
                effects.push(Effect::StoreAppLinkVerifyTip);
            }
            self.after_app_links(effects);
        }
    }

    /// The app-link settings opened, or failed to.
    pub(super) fn app_link_settings_opened<L>(
        &mut self,
        succeeded: bool,
        effects: &mut Vec<Effect<L>>,
    ) {
        if self.startup != Phase::AppLinkSettings {
            return;
        }
        if !succeeded {
            effects.push(Effect::OpenApplicationDetails);
        }
        self.after_app_links(effects);
    }

    fn after_app_links<L>(&mut self, effects: &mut Vec<Effect<L>>) {
        if self.config.has_network {
            self.startup = Phase::Update;
            effects.push(Effect::CheckForUpdate);
        } else {
            self.startup = Phase::Finished;
            self.push_snackbar(Owner::Startup, Snackbar::plain(Message::NoNetwork), effects);
        }
    }

    /// The update check ended: `Ok` tells whether a newer release exists.
    pub(super) fn update_checked<L>(
        &mut self,
        result: Result<bool, String>,
        effects: &mut Vec<Effect<L>>,
    ) {
        if self.startup != Phase::Update {
            return;
        }
        match result {
            Ok(true) => {
                self.startup = Phase::UpdateOffer;
                self.open_dialog(Dialog::NewVersion, effects);
            }
            Ok(false) => self.startup = Phase::Finished,
            Err(text) => self.update_failed(text, effects),
        }
    }

    /// The update offer ended.
    pub(super) fn new_version_offered<L>(
        &mut self,
        result: Result<(), String>,
        effects: &mut Vec<Effect<L>>,
    ) {
        if self.startup != Phase::UpdateOffer {
            return;
        }
        if self.dialog == Some(Dialog::NewVersion) {
            self.dialog = None;
        }
        match result {
            Ok(()) => self.startup = Phase::Finished,
            Err(text) => self.update_failed(text, effects),
        }
    }

    fn update_failed<L>(&mut self, text: String, effects: &mut Vec<Effect<L>>) {
        self.startup = Phase::Finished;
        self.push_snackbar(
            Owner::Startup,
            Snackbar::plain(Message::UpdateFailed(text)),
            effects,
        );
    }
}

#[cfg(test)]
mod tests;
