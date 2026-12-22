//! What the application root does for the shell's effects: it numbers the
//! snackbars and toasts the renderer shows, runs the startup checks, the
//! clipboard check and the platform queries, and follows the settings the
//! shell reacts to.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::settings::catalog;
use ehviewer_effects::request::Request;
use ehviewer_effects::settings::Screen;
use ehviewer_screen_rules::shell::clipboard::ClipboardSnapshot;
use ehviewer_screen_rules::shell::snackbar::{
    Message as SnackbarMessage, Snackbar, SnackbarResult,
};
use ehviewer_screen_rules::shell::{Action, Effect};
use tokio::runtime::Handle;

use super::{Navigator, Query};
use crate::env::{Configuration, Failure, Offer};
use crate::root::Toast;
use crate::scope::{self, Scope, Slot};

/// What a task of the root delivers.
enum Message {
    Location(bool),
    Checked(Result<Option<Offer>, Failure>),
    Installed(Result<(), Failure>),
    ClipboardDue,
    Hashed(Result<String, Failure>),
}

/// The state behind the root's effects.
pub(super) struct Host {
    scope: Scope<Message>,
    location: Slot,
    update: Slot,
    install: Slot,
    clipboard: Slot,
    image: Slot,
    snackbar_serial: u64,
    toasts: VecDeque<Toast>,
    toast_ids: u64,
    offer: Option<Offer>,
    /// Why the last update check or install failed.
    update_failure: Option<Failure>,
    metered_warning: bool,
    /// The settings the shell follows.
    config: Arc<dyn Configuration>,
    /// The settings revision they were last read at; `None` to read them.
    settings_read: Option<u64>,
    /// The secure-screen setting is followed.
    observing_secure_screen: bool,
    /// The secure-screen value last reported.
    secure_screen: Option<bool>,
}

impl Host {
    /// A host whose tasks run on `handle` and that follows the settings of
    /// `config`, whose writes wake the pump; `metered_warning` is the setting
    /// the shell started with.
    pub(super) fn new(
        handle: Handle,
        config: Arc<dyn Configuration>,
        metered_warning: bool,
    ) -> Self {
        config.on_change(scope::wake);
        Self {
            config,
            scope: Scope::new(handle),
            location: Slot::default(),
            update: Slot::default(),
            install: Slot::default(),
            clipboard: Slot::default(),
            image: Slot::default(),
            snackbar_serial: 0,
            toasts: VecDeque::new(),
            toast_ids: 0,
            offer: None,
            metered_warning,
            settings_read: None,
            update_failure: None,
            observing_secure_screen: false,
            secure_screen: None,
        }
    }

    /// The number of the snackbar showing; it moves whenever a snackbar
    /// appears or goes.
    pub(super) const fn snackbar_serial(&self) -> u64 {
        self.snackbar_serial
    }

    /// The failure behind the snackbar `snackbar`, when it reports a failed
    /// update.
    pub(super) fn failure_of(&self, snackbar: &Snackbar) -> Option<Failure> {
        let SnackbarMessage::UpdateFailed(text) = &snackbar.message else {
            return None;
        };
        self.update_failure
            .clone()
            .filter(|failure| failure.to_string() == *text)
    }

    /// The toast to show.
    pub(super) fn toast(&self) -> Option<Toast> {
        self.toasts.front().cloned()
    }

    /// The release the update check found.
    pub(super) const fn offer(&self) -> Option<&Offer> {
        self.offer.as_ref()
    }
}

impl Navigator {
    /// Runs the effects of the shell that no navigation covers, and those
    /// they cause; `true` when the system is to handle Back.
    pub(super) fn run(&mut self, effects: Vec<Effect<Query>>) -> bool {
        let mut system = false;
        let mut queue = VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            match effect {
                Effect::LetSystemHandleBack => system = true,
                Effect::PromptUrlText { initial } => self.root.prompt(initial),
                Effect::CopyToClipboard(text) => self.copy(text),
                Effect::ShowSnackbar(_) | Effect::DismissSnackbar => {
                    self.host.snackbar_serial += 1;
                }
                Effect::ShowToast(text) => {
                    self.host.toast_ids += 1;
                    self.host.toasts.push_back(Toast {
                        id: self.host.toast_ids,
                        text,
                    });
                }
                Effect::ObserveSecureScreen => {
                    self.host.observing_secure_screen = true;
                    self.host.settings_read = None;
                }
                Effect::SetSecureScreen(secure) => {
                    self.perform(Request::SetSecureScreen(secure));
                }
                Effect::CheckDownloadLocation => {
                    let work = self.env.configuration().download_location_valid();
                    self.host.scope.spawn(&self.host.location, async move {
                        Message::Location(work.await)
                    });
                }
                Effect::ReadAppLinks => {
                    let unverified = self.env.effects().app_links_unverified();
                    queue.extend(self.dispatch(Action::AppLinksRead(unverified)));
                }
                Effect::StoreAppLinkVerifyTip => {
                    let stored = self
                        .env
                        .configuration()
                        .set_flag(catalog::APP_LINK_VERIFY_TIP, true);
                    if let Err(failure) = stored {
                        log::warn!("The app link tip was not stored: {failure}");
                    }
                }
                Effect::OpenAppLinkSettings => {
                    let succeeded = self.open_settings(Screen::OpenByDefault);
                    queue.extend(self.dispatch(Action::AppLinkSettingsOpened { succeeded }));
                }
                Effect::OpenApplicationDetails => {
                    self.open_settings(Screen::ApplicationDetails);
                }
                Effect::OpenInternetPanel => {
                    self.open_settings(Screen::InternetPanel);
                }
                Effect::CheckForUpdate => {
                    let work = self.env.configuration().check_update(false);
                    self.host.scope.spawn(&self.host.update, async move {
                        Message::Checked(work.await)
                    });
                }
                Effect::InstallNewVersion => {
                    if let Some(offer) = self.host.offer.clone() {
                        self.install(offer);
                    } else {
                        queue.extend(self.dispatch(Action::NewVersionOffered(Ok(()))));
                    }
                }
                Effect::ScheduleClipboardRead { delay_ms } => {
                    self.host.scope.spawn(&self.host.clipboard, async move {
                        tokio::time::sleep(Duration::from_millis(u64::from(delay_ms))).await;
                        Message::ClipboardDue
                    });
                }
                Effect::HashImage { stream } => self.hash_image(stream),
                Effect::CancelClipboardRead => self.host.clipboard.invalidate(),
                Effect::StoreClipboardHash(hash) => {
                    let stored = self
                        .env
                        .configuration()
                        .set_number(catalog::CLIPBOARD_TEXT_HASH_CODE, hash);
                    if let Err(failure) = stored {
                        log::warn!("The clipboard hash was not stored: {failure}");
                    }
                }
                Effect::ClearDownloadService => self.env.downloads().forget_ended(),
                Effect::QueryMeteredNetwork => {
                    let metered = self.env.effects().metered_network();
                    queue.extend(self.dispatch(Action::MeteredNetworkRead(metered)));
                }
                _ => {}
            }
        }
        self.changes.bump();
        system
    }

    /// Takes what the root's tasks delivered and the settings that changed;
    /// `true` when something moved.
    pub(super) fn pump_host(&mut self) -> bool {
        let mut moved = self.sync_settings();
        while let Some(message) = self.host.scope.try_next() {
            moved = true;
            let action = match message {
                Message::Location(valid) => Action::DownloadLocationChecked { valid },
                Message::Checked(Ok(offer)) => {
                    let found = offer.is_some();
                    self.host.offer = offer;
                    Action::UpdateChecked(Ok(found))
                }
                Message::Checked(Err(failure)) => {
                    let text = failure.to_string();
                    self.host.update_failure = Some(failure);
                    Action::UpdateChecked(Err(text))
                }
                Message::Installed(result) => {
                    Action::NewVersionOffered(result.map_err(|failure| {
                        let text = failure.to_string();
                        self.host.update_failure = Some(failure);
                        text
                    }))
                }
                Message::ClipboardDue => self.clipboard_read(),
                Message::Hashed(Ok(hash)) => Action::ImageHashed(hash),
                Message::Hashed(Err(failure)) => {
                    log::warn!("The shared image was not read: {failure}");
                    Action::ImageHashFailed
                }
            };
            self.act(action);
        }
        moved
    }

    /// Reports the settings the shell follows when they changed; they are read
    /// only after a setting was written.
    fn sync_settings(&mut self) -> bool {
        let config = Arc::clone(&self.host.config);
        let revision = config.revision();
        if self.host.settings_read == Some(revision) {
            return false;
        }
        self.host.settings_read = Some(revision);
        let mut moved = false;
        let metered = config.flag(catalog::METERED_NETWORK_WARNING);
        if metered != self.host.metered_warning {
            self.host.metered_warning = metered;
            self.act(Action::MeteredWarningChanged(metered));
            moved = true;
        }
        if self.host.observing_secure_screen {
            let secure = config.flag(catalog::ENABLED_SECURITY);
            if self.host.secure_screen != Some(secure) {
                self.host.secure_screen = Some(secure);
                self.act(Action::SecureScreenSetting(secure));
                moved = true;
            }
        }
        moved
    }

    /// The clipboard as the check reads it. A clipboard the platform has no
    /// link in counts as classified: not a URL.
    fn clipboard_read(&self) -> Action {
        let text = self.env.effects().clipboard_url();
        Action::ClipboardRead {
            snapshot: ClipboardSnapshot {
                url_confidence: text.is_none().then_some(0.0),
                first_item_text: text,
            },
            stored_hash: self
                .env
                .configuration()
                .number(catalog::CLIPBOARD_TEXT_HASH_CODE),
        }
    }

    /// Reads the shared image behind `stream` and fingerprints it.
    fn hash_image(&mut self, stream: String) {
        let work = self.env.searches().image_hash(stream);
        self.host
            .scope
            .spawn(&self.host.image, async move { Message::Hashed(work.await) });
    }

    /// Backs the database up when the setting says so, downloads the package
    /// of `offer` and installs it.
    fn install(&mut self, offer: Offer) {
        let config = self.env.configuration();
        let backup = config.flag(catalog::BACKUP_BEFORE_UPDATE);
        self.host.scope.spawn(&self.host.install, async move {
            let result = async {
                if backup {
                    config.backup_database().await?;
                }
                config.download_update(offer).await?;
                config.install_update().await
            }
            .await;
            Message::Installed(result)
        });
    }

    fn perform(&self, request: Request) -> bool {
        match self.env.effects().perform(request) {
            Ok(_) => true,
            Err(error) => {
                log::warn!("The platform did not perform the request: {error}");
                false
            }
        }
    }

    fn copy(&mut self, text: String) {
        let copied = self.perform(Request::CopyText {
            text,
            sensitive: false,
        });
        if copied {
            self.announce_copy();
        }
    }

    /// Says that a text reached the clipboard, where the system does not. A
    /// toast, which stays above the sheet or dialog that copied.
    pub(super) fn announce_copy(&mut self) {
        if let Some(notice) = self.env.copy_notice() {
            self.tip(notice, true);
        }
    }

    fn open_settings(&self, screen: Screen) -> bool {
        self.perform(Request::OpenSettings(screen))
    }

    /// A tip from a screen: a snackbar, or a toast when `use_toast`.
    pub fn tip(&mut self, message: String, use_toast: bool) {
        self.act(Action::Tip { message, use_toast });
    }

    /// The snackbar numbered `serial` ended; a snackbar the shell replaced
    /// meanwhile is not the showing one and is ignored.
    pub fn snackbar_finished(&mut self, serial: u64, performed: bool) {
        if serial != self.host.snackbar_serial {
            return;
        }
        self.act(Action::SnackbarFinished(if performed {
            SnackbarResult::ActionPerformed
        } else {
            SnackbarResult::Dismissed
        }));
    }

    /// The snackbar host measured its height, in dp.
    pub fn snackbar_measured(&mut self, height_dp: f32) {
        if (self.shell.view().snackbar_padding_dp - height_dp).abs() >= f32::EPSILON {
            self.act(Action::SnackbarHostMeasured { height_dp });
        }
    }

    /// The toast numbered `id` was shown.
    pub fn toast_shown(&mut self, id: u64) {
        if self.host.toasts.front().is_some_and(|toast| toast.id == id) {
            self.host.toasts.pop_front();
            self.changes.bump();
        }
    }

    /// The confirm button of the dialog on screen was pressed.
    pub fn confirm_dialog(&mut self) {
        self.act(Action::DialogConfirmed);
    }

    /// The cancel button of the dialog on screen was pressed.
    pub fn cancel_dialog(&mut self) {
        self.act(Action::DialogCancelPressed);
    }

    /// The box of the app-link dialog was set.
    pub fn check_app_link_box(&mut self, checked: bool) {
        self.act(Action::AppLinkBoxChecked(checked));
    }

    /// A new activity attached: its window has nothing of what the
    /// application set on the one before, so all of it is set again.
    pub fn attached(&mut self) {
        self.host.secure_screen = None;
        self.host.settings_read = None;
        for entry in &mut self.stack {
            entry.model.on_attached();
        }
    }

    /// The activity resumed.
    pub fn resumed(&mut self) {
        self.env.configuration().resumed();
        self.act(Action::Resumed);
        self.lock_lifecycle(true);
    }

    /// The activity paused.
    pub fn paused(&mut self) {
        self.act(Action::Paused);
        self.lock_lifecycle(false);
    }
}
