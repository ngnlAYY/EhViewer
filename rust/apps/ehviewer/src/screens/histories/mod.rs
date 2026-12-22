//! The history screen's side of the host over the services.

use std::sync::Arc;

use ehviewer_data::settings::TypedRead;
use ehviewer_data::{Data, HistoryPage};
use ehviewer_domain::settings::catalog;
use ehviewer_screens::env::{Failure, Histories, HistoryOptions, HistoryPage as Page, Work};

use super::blocking::try_blocking;
use super::failure::failure;
use super::settings_read;
use crate::services::VisitLog;

/// The paged history, its deletions and its settings over the services.
pub(super) struct Visits {
    pub data: Arc<Data>,
    pub settings: ehviewer_preferences::shared::SharedPreferences,
    /// The visits that may still be on their way into the history.
    pub log: VisitLog,
}

fn page(page: HistoryPage) -> Page {
    Page {
        galleries: page.galleries,
        total: page.total,
        next: page.next,
    }
}

impl Histories for Visits {
    fn options(&self) -> HistoryOptions {
        settings_read::read(&self.settings, |preferences| HistoryOptions {
            show_pages: preferences.flag(catalog::SHOW_GALLERY_PAGES),
            show_progress: preferences.flag(catalog::SHOW_READING_PROGRESS),
            animate_items: preferences.flag(catalog::ANIMATE_ITEMS),
        })
    }

    fn generation(&self) -> u64 {
        self.log.stored()
    }

    fn first(&self, keyword: Option<String>, size: i32) -> Work<Result<Page, Failure>> {
        let data = Arc::clone(&self.data);
        let log = self.log.clone();
        try_blocking(move || {
            log.wait();
            data.history_first(keyword.as_deref(), size)
                .map(page)
                .map_err(failure)
        })
    }

    fn after(
        &self,
        keyword: Option<String>,
        key: i32,
        size: i32,
        total: i32,
    ) -> Work<Result<Page, Failure>> {
        let data = Arc::clone(&self.data);
        let log = self.log.clone();
        try_blocking(move || {
            log.wait();
            data.history_after(keyword.as_deref(), key, size, total)
                .map(page)
                .map_err(failure)
        })
    }

    fn delete(&self, gallery_id: i64) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        let log = self.log.clone();
        try_blocking(move || {
            log.wait();
            data.delete_history(gallery_id).map_err(failure)
        })
    }

    fn clear(&self) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        let log = self.log.clone();
        try_blocking(move || {
            log.wait();
            data.clear_history().map_err(failure)
        })
    }
}

#[cfg(test)]
mod tests;
