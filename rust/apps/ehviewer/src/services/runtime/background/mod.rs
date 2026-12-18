//! The tasks that run after the services are returned.
//!
//! The session is restored first. Then the tag dictionary is refreshed and
//! these run beside it: the download list is prepared and its metadata read
//! from the files, the oldest crash reports and saved pages are deleted, the
//! download location's media marker is set and the scratch directories are
//! emptied, and, while the setting is on, the daily event check runs. A task
//! that fails is logged; the others go on.

use ehviewer_domain::settings::catalog;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::Notify;

use ehviewer_data::Data;
use ehviewer_data::session::SessionController;
use ehviewer_download::{FilterMode, Library};
use ehviewer_engine::Engine;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use tokio::task::JoinSet;

use crate::services::cleanup::{REPORTS_KEPT, keep_no_media, trim_directory};
use crate::services::session::Identity;
use crate::services::startup::REQUEST_NEWS;
use crate::services::stored::boolean;
use crate::services::tags::TagDatabase;
use crate::services::{Error, Layout};

const DOWNLOAD_FILTER_MODE: &str = catalog::DOWNLOAD_FILTER_MODE.key;
const MEDIA_SCAN: &str = catalog::MEDIA_SCAN.key;

/// What the background tasks report to the rest of the application.
#[derive(Debug, Default)]
pub struct Progress {
    initialized: AtomicBool,
    ready: Notify,
    notices: Mutex<Vec<String>>,
}

impl Progress {
    /// Whether the download list is prepared for the screens.
    #[must_use]
    pub fn initialized(&self) -> bool {
        self.initialized.load(Ordering::SeqCst)
    }

    /// Waits until [`Self::initialized`] becomes `true`.
    pub async fn wait_initialized(&self) {
        loop {
            let notified = self.ready.notified();
            if self.initialized() {
                return;
            }
            notified.await;
        }
    }

    /// The event notices the daily check found since the last call.
    #[must_use]
    pub fn take_notices(&self) -> Vec<String> {
        std::mem::take(&mut *self.notices.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn post(&self, notice: String) {
        self.notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(notice);
    }
}

/// What the tasks work on.
pub(in crate::services) struct Job {
    pub settings: SharedPreferences,
    pub identity: Arc<dyn Identity>,
    pub session: Arc<SessionController>,
    pub engine: Engine,
    pub data: Arc<Data>,
    pub library: Arc<Library>,
    pub tags: Arc<TagDatabase>,
    pub layout: Layout,
    pub progress: Arc<Progress>,
}

/// Runs the tasks and returns when the last one ends.
pub(in crate::services) async fn run(job: Job) {
    let job = Arc::new(job);
    if let Err(error) = job.session.restore().await {
        log::error!("Session restore failed: {error}");
    }
    let mut tasks = JoinSet::new();
    let tags = Arc::clone(&job);
    tasks.spawn(async move { tags.tags.refresh(&tags.engine).await });
    let downloads = Arc::clone(&job);
    tasks.spawn_blocking(move || downloads.prepare_downloads());
    let reports = Arc::clone(&job);
    tasks.spawn_blocking(move || reports.trim_reports());
    let cleanup = Arc::clone(&job);
    tasks.spawn_blocking(move || cleanup.clean_downloads());
    let daily = Arc::clone(&job);
    tasks.spawn(async move { daily.check_events().await });
    while tasks.join_next().await.is_some() {}
}

impl Job {
    /// Groups downloads by label when the user has labels and never chose a
    /// grouping, marks the list ready, and reads the metadata of the
    /// downloads from their files.
    fn prepare_downloads(&self) {
        if let Err(error) = self.library.import_existing_downloads() {
            log::error!("Download import failed: {error}");
        }
        if let Err(error) = self.group_by_label() {
            log::error!("Download grouping failed: {error}");
        }
        self.progress.initialized.store(true, Ordering::SeqCst);
        self.progress.ready.notify_waiters();
        if let Err(error) = self.library.read_metadata_from_local() {
            log::error!("Download metadata failed: {error}");
        }
    }

    fn group_by_label(&self) -> Result<(), ehviewer_preferences::store::Error> {
        if self.library.labels().is_empty() {
            return Ok(());
        }
        self.settings.change(|preferences| {
            if preferences.get(DOWNLOAD_FILTER_MODE).is_none() {
                preferences.set(
                    DOWNLOAD_FILTER_MODE.to_owned(),
                    Value::Integer(FilterMode::Custom.flag()),
                );
            }
        })?;
        Ok(())
    }

    /// Deletes the oldest crash reports and saved pages.
    fn trim_reports(&self) {
        for directory in [&self.layout.crash, &self.layout.parse_error]
            .into_iter()
            .flatten()
        {
            if let Err(error) = trim_directory(directory, REPORTS_KEPT) {
                log::error!("Report cleanup failed: {error}");
            }
        }
    }

    /// Sets the media marker of the download location, then empties the
    /// scratch directories.
    fn clean_downloads(&self) {
        match self.flag(MEDIA_SCAN) {
            Ok(media_scan) => {
                if let Err(error) = keep_no_media(&**self.library.location(), media_scan) {
                    log::error!("Media marker failed: {error}");
                }
            }
            Err(error) => log::error!("Media marker failed: {error}"),
        }
        if let Err(error) = self.layout.clear_temp() {
            log::error!("Scratch cleanup failed: {error}");
        }
    }

    /// Runs the daily event check while the setting asks for it.
    async fn check_events(&self) {
        match self.flag(REQUEST_NEWS) {
            Ok(false) => {}
            Ok(true) => match self.data.check_dawn(self.identity.has_signed_in()).await {
                Ok(Some(notice)) => self.progress.post(notice),
                Ok(None) => {}
                Err(error) => log::error!("Daily check failed: {error}"),
            },
            Err(error) => log::error!("Daily check failed: {error}"),
        }
    }

    /// The switch stored under `key`, off while it is absent.
    fn flag(&self, key: &'static str) -> Result<bool, Error> {
        boolean(&self.settings.read()?, key, false)
    }
}

#[cfg(test)]
mod tests;
