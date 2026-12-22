//! The downloads screen's side of the host over the services.

use std::sync::Arc;

use ehviewer_data::settings::TypedRead;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::settings::catalog::{self, Setting};
use ehviewer_download::service::Command;
use ehviewer_download::sort_mode;
use ehviewer_download::{FilterMode, Item, Library, Manager, Service, SortMode};
use ehviewer_effects::sdk::Sdk;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    Borrowed, DefaultLabel, DownloadEvent, DownloadFeed, DownloadOptions, Downloads, Failure, Work,
};
use ehviewer_storage::icu_like;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::services::{Progress, Starter};

use super::blocking::try_blocking;
use super::failure::failure;
use super::settings_read;

/// The download list, its labels, its queue and its settings over the
/// services.
pub(super) struct Queue {
    pub downloads: Arc<Manager>,
    /// How downloads are started on a host with a download service.
    pub starter: Option<Starter>,
    pub settings: SharedPreferences,
    pub progress: Arc<Progress>,
    /// The API level of the device.
    pub sdk: u32,
}

impl Queue {
    fn library(&self) -> &Arc<Library> {
        self.downloads.library()
    }

    fn write(&self, setting: Setting, value: Option<Value>) {
        settings_read::write_value(&self.settings, setting.key, value);
    }

    /// Runs a command that starts downloads: through the download service
    /// where the host has one, so that it runs in the foreground with its
    /// notification, and on the manager otherwise.
    fn starting(&self, command: Command) -> Work<Result<(), Failure>> {
        if let Some(starter) = &self.starter {
            let starter = Arc::clone(starter);
            return Box::pin(async move { starter(command).await.map_err(failure) });
        }
        let service = Service::new(Arc::clone(&self.downloads));
        Box::pin(async move { service.handle(command).await.map(drop).map_err(failure) })
    }
}

struct Events(UnboundedReceiver<DownloadEvent>);

impl DownloadFeed for Events {
    fn next(&mut self) -> Borrowed<'_, Option<DownloadEvent>> {
        Box::pin(self.0.recv())
    }

    fn try_next(&mut self) -> Option<DownloadEvent> {
        self.0.try_recv().ok()
    }
}

impl Downloads for Queue {
    fn initialized(&self) -> bool {
        self.progress.initialized()
    }

    fn ready(&self) -> Work<()> {
        let progress = Arc::clone(&self.progress);
        Box::pin(async move {
            progress.wait_initialized().await;
        })
    }

    fn options(&self) -> DownloadOptions {
        let (sort, grouping, japanese_title) = match self.library().settings() {
            Ok(settings) => (
                settings.sort_mode,
                settings.filter_mode,
                settings.japanese_title,
            ),
            Err(error) => {
                log::error!("download settings: {error}");
                (sort_mode::DEFAULT, FilterMode::DEFAULT, false)
            }
        };
        settings_read::read(&self.settings, |preferences| {
            let text = |setting| preferences.text(setting).map(str::to_owned);
            DownloadOptions {
                grid: preferences.flag(catalog::GRID_VIEW),
                sort,
                grouping,
                show_progress: preferences.flag(catalog::SHOW_READING_PROGRESS),
                japanese_title,
                recent_label: text(catalog::RECENT_DOWNLOAD_LABEL),
                default_label: if preferences.flag(catalog::HAS_DEFAULT_DOWNLOAD_LABEL) {
                    text(catalog::DEFAULT_DOWNLOAD_LABEL)
                        .map_or(DefaultLabel::Ungrouped, DefaultLabel::Label)
                } else {
                    DefaultLabel::Ask
                },
            }
        })
    }

    fn set_grid(&self, grid: bool) {
        self.write(catalog::GRID_VIEW, Some(Value::Boolean(grid)));
    }

    fn set_grouping(&self, grouping: FilterMode) {
        self.write(
            catalog::DOWNLOAD_FILTER_MODE,
            Some(Value::Integer(grouping.flag())),
        );
    }

    fn set_recent_label(&self, label: Option<&str>) {
        self.write(
            catalog::RECENT_DOWNLOAD_LABEL,
            label.map(|label| Value::String(label.to_owned())),
        );
    }

    fn set_default_label(&self, label: DefaultLabel) {
        self.write(
            catalog::HAS_DEFAULT_DOWNLOAD_LABEL,
            Some(Value::Boolean(label != DefaultLabel::Ask)),
        );
        match label {
            DefaultLabel::Ask => {}
            DefaultLabel::Ungrouped => self.write(catalog::DEFAULT_DOWNLOAD_LABEL, None),
            DefaultLabel::Label(label) => {
                self.write(catalog::DEFAULT_DOWNLOAD_LABEL, Some(Value::String(label)));
            }
        }
    }

    fn sort(&self, mode: SortMode) -> Result<(), Failure> {
        self.write(
            catalog::DOWNLOAD_SORT_MODE,
            Some(Value::Integer(mode.encode())),
        );
        self.library().sort(mode).map_err(failure)
    }

    fn items(&self) -> Vec<Item> {
        self.library().items()
    }

    fn visible(
        &self,
        mode: FilterMode,
        label: Option<&str>,
        state: Option<i32>,
        keyword: &str,
    ) -> Vec<i64> {
        self.library().filter(mode, label, state, keyword)
    }

    fn labels(&self) -> Vec<String> {
        self.library()
            .labels()
            .into_iter()
            .map(|label| label.label)
            .collect()
    }

    fn search_labels(&self, keyword: &str, limit: usize) -> Vec<String> {
        let pattern = format!("%{keyword}%");
        self.labels()
            .into_iter()
            .filter(|label| icu_like::matches(&pattern, label))
            .take(limit)
            .collect()
    }

    fn add_label(&self, name: &str) -> Result<(), Failure> {
        self.library()
            .add_label(Some(name))
            .map(|_| ())
            .map_err(failure)
    }

    fn rename_label(&self, from: &str, to: &str) -> Result<(), Failure> {
        self.library().rename_label(from, to).map_err(failure)
    }

    fn delete_label(&self, label: &str) -> Result<(), Failure> {
        self.library().delete_label(label).map_err(failure)
    }

    fn move_label(&self, from: usize, to: usize) -> Result<(), Failure> {
        self.library().move_label(from, to).map_err(failure)
    }

    fn change_label(&self, gallery_ids: &[i64], label: Option<&str>) -> Result<(), Failure> {
        match self.library().change_label(gallery_ids, label) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Failure::new("the label does not exist")),
            Err(error) => Err(failure(error)),
        }
    }

    fn start(
        &self,
        gallery: GalleryItemSummary,
        label: Option<String>,
    ) -> Work<Result<(), Failure>> {
        self.starting(Command::Start {
            gallery: Box::new(gallery),
            label,
        })
    }

    fn asks_notifications(&self) -> bool {
        Sdk::new(self.sdk).requests_notification_permission()
    }

    #[cfg(target_os = "android")]
    fn forget_ended(&self) {
        if let Some(controller) = ehviewer_android::service::controller() {
            controller.clear();
        }
    }

    /// A host without the download service has no notification to clear.
    #[cfg(not(target_os = "android"))]
    fn forget_ended(&self) {}

    fn start_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>> {
        self.starting(Command::StartRange(gallery_ids))
    }

    fn start_all(&self) -> Work<Result<(), Failure>> {
        self.starting(Command::StartAll)
    }

    fn stop(&self, gallery_id: i64) -> Work<Result<(), Failure>> {
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move { downloads.stop_download(gallery_id).await.map_err(failure) })
    }

    fn stop_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>> {
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move { downloads.stop_range(&gallery_ids).await.map_err(failure) })
    }

    fn stop_all(&self) -> Work<Result<(), Failure>> {
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move { downloads.stop_all().await.map_err(failure) })
    }

    fn delete_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>> {
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move { downloads.delete_range(&gallery_ids).await.map_err(failure) })
    }

    fn delete_files(&self, items: Vec<Item>) -> Work<Result<(), Failure>> {
        let library = Arc::clone(self.library());
        try_blocking(move || {
            for item in &items {
                library.remove_files(item).map_err(failure)?;
            }
            Ok(())
        })
    }

    fn reset_reading_progress(&self) -> Result<(), Failure> {
        self.library().reset_all_reading_progress().map_err(failure)
    }

    fn events(&self) -> Box<dyn DownloadFeed> {
        Box::new(Events(self.library().subscribe()))
    }
}

#[cfg(test)]
mod tests;
