//! The downloads screen's side of the host over the services.

use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::settings::catalog;
use ehviewer_download::sort_mode;
use ehviewer_download::{FilterMode, Item, Library, Manager, SortMode};
use ehviewer_effects::sdk::Sdk;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    Borrowed, DefaultLabel, DownloadEvent, DownloadFeed, DownloadOptions, Downloads, Failure, Work,
};
use ehviewer_storage::icu_like;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::services::Progress;

use super::failure::failure;

const GRID_VIEW: &str = catalog::GRID_VIEW.key;
const SHOW_READING_PROGRESS: &str = catalog::SHOW_READING_PROGRESS.key;
const RECENT_DOWNLOAD_LABEL: &str = catalog::RECENT_DOWNLOAD_LABEL.key;
const HAS_DEFAULT_DOWNLOAD_LABEL: &str = catalog::HAS_DEFAULT_DOWNLOAD_LABEL.key;
const DEFAULT_DOWNLOAD_LABEL: &str = catalog::DEFAULT_DOWNLOAD_LABEL.key;
const DOWNLOAD_SORT_MODE: &str = catalog::DOWNLOAD_SORT_MODE.key;
const DOWNLOAD_FILTER_MODE: &str = catalog::DOWNLOAD_FILTER_MODE.key;

/// How often the preparation of the download list is looked at.
const READY_POLL: Duration = Duration::from_millis(50);

/// The download list, its labels, its queue and its settings over the
/// services.
pub(super) struct Queue {
    pub downloads: Arc<Manager>,
    pub settings: SharedPreferences,
    pub progress: Arc<Progress>,
    /// The API level of the device.
    pub sdk: u32,
}

impl Queue {
    fn library(&self) -> &Arc<Library> {
        self.downloads.library()
    }

    fn read<T>(&self, pick: impl FnOnce(&Preferences) -> T) -> Option<T> {
        self.settings
            .read()
            .ok()
            .map(|preferences| pick(&preferences))
    }

    fn write(&self, key: &str, value: Option<Value>) {
        let stored = self.settings.change(|preferences| match value {
            Some(value) => preferences.set(key.to_owned(), value),
            None => {
                preferences.remove(key);
            }
        });
        if let Err(error) = stored {
            log::error!("setting {key}: {error}");
        }
    }
}

fn flag(preferences: &Preferences, key: &str) -> bool {
    matches!(preferences.get(key), Some(Value::Boolean(true)))
}

fn text(preferences: &Preferences, key: &str) -> Option<String> {
    match preferences.get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    }
}

struct Events(UnboundedReceiver<DownloadEvent>);

impl DownloadFeed for Events {
    fn next(&mut self) -> Borrowed<'_, Option<DownloadEvent>> {
        Box::pin(self.0.recv())
    }
}

impl Downloads for Queue {
    fn initialized(&self) -> bool {
        self.progress.initialized()
    }

    fn ready(&self) -> Work<()> {
        let progress = Arc::clone(&self.progress);
        Box::pin(async move {
            while !progress.initialized() {
                tokio::time::sleep(READY_POLL).await;
            }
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
        let (grid, show_progress, recent_label, has_default, default_label) = self
            .read(|preferences| {
                (
                    flag(preferences, GRID_VIEW),
                    flag(preferences, SHOW_READING_PROGRESS),
                    text(preferences, RECENT_DOWNLOAD_LABEL),
                    flag(preferences, HAS_DEFAULT_DOWNLOAD_LABEL),
                    text(preferences, DEFAULT_DOWNLOAD_LABEL),
                )
            })
            .unwrap_or_default();
        DownloadOptions {
            grid,
            sort,
            grouping,
            show_progress,
            japanese_title,
            recent_label,
            default_label: match (has_default, default_label) {
                (false, _) => DefaultLabel::Ask,
                (true, None) => DefaultLabel::Ungrouped,
                (true, Some(label)) => DefaultLabel::Label(label),
            },
        }
    }

    fn set_grid(&self, grid: bool) {
        self.write(GRID_VIEW, Some(Value::Boolean(grid)));
    }

    fn set_grouping(&self, grouping: FilterMode) {
        self.write(DOWNLOAD_FILTER_MODE, Some(Value::Integer(grouping.flag())));
    }

    fn set_recent_label(&self, label: Option<&str>) {
        self.write(
            RECENT_DOWNLOAD_LABEL,
            label.map(|label| Value::String(label.to_owned())),
        );
    }

    fn set_default_label(&self, label: DefaultLabel) {
        self.write(
            HAS_DEFAULT_DOWNLOAD_LABEL,
            Some(Value::Boolean(label != DefaultLabel::Ask)),
        );
        match label {
            DefaultLabel::Ask => {}
            DefaultLabel::Ungrouped => self.write(DEFAULT_DOWNLOAD_LABEL, None),
            DefaultLabel::Label(label) => {
                self.write(DEFAULT_DOWNLOAD_LABEL, Some(Value::String(label)));
            }
        }
    }

    fn sort(&self, mode: SortMode) -> Result<(), Failure> {
        self.write(DOWNLOAD_SORT_MODE, Some(Value::Integer(mode.encode())));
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
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move {
            downloads
                .start_download(&gallery, label.as_deref())
                .await
                .map_err(failure)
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
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move { downloads.start_range(&gallery_ids).await.map_err(failure) })
    }

    fn start_all(&self) -> Work<Result<(), Failure>> {
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move { downloads.start_all().await.map_err(failure) })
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
        Box::pin(async move {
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
