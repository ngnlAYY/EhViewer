//! The history screen's side of the host over the services.

use std::sync::Arc;

use ehviewer_data::{Data, HistoryPage};
use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Failure, Histories, HistoryOptions, HistoryPage as Page, Work};

const SHOW_GALLERY_PAGES: &str = catalog::SHOW_GALLERY_PAGES.key;
const SHOW_READING_PROGRESS: &str = catalog::SHOW_READING_PROGRESS.key;
const ANIMATE_ITEMS: &str = catalog::ANIMATE_ITEMS.key;

/// The paged history, its deletions and its settings over the services.
pub(super) struct Visits {
    pub data: Arc<Data>,
    pub settings: ehviewer_preferences::shared::SharedPreferences,
}

fn failure(error: impl std::fmt::Display) -> Failure {
    Failure::new(error.to_string())
}

fn page(page: HistoryPage) -> Page {
    Page {
        galleries: page.galleries,
        total: page.total,
        next: page.next,
    }
}

impl Visits {
    fn flag(&self, key: &str, default: bool) -> bool {
        self.settings
            .read()
            .ok()
            .and_then(|preferences| match preferences.get(key) {
                Some(Value::Boolean(value)) => Some(*value),
                _ => None,
            })
            .unwrap_or(default)
    }
}

impl Histories for Visits {
    fn options(&self) -> HistoryOptions {
        HistoryOptions {
            show_pages: self.flag(SHOW_GALLERY_PAGES, true),
            show_progress: self.flag(SHOW_READING_PROGRESS, false),
            animate_items: self.flag(ANIMATE_ITEMS, true),
        }
    }

    fn first(&self, keyword: Option<String>, size: i32) -> Work<Result<Page, Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move {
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
        Box::pin(async move {
            data.history_after(keyword.as_deref(), key, size, total)
                .map(page)
                .map_err(failure)
        })
    }

    fn delete(&self, gallery_id: i64) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move { data.delete_history(gallery_id).map_err(failure) })
    }

    fn clear(&self) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move { data.clear_history().map_err(failure) })
    }
}

#[cfg(test)]
mod tests;
