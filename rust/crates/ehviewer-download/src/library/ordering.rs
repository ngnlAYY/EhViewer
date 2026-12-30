//! Sorting, inserting and filtering the download list.

use ehviewer_domain::download_catalog::{DownloadFilter, compare_downloads, download_matcher};

use super::Library;
use crate::FilterMode;
use crate::error::Error;
use crate::item::Item;
use crate::settings::Settings;
use crate::sort_mode::SortMode;

pub(super) fn arrange(items: &mut [Item], settings: Settings) {
    arrange_by(items, settings.sort_mode, settings.japanese_title);
}

/// A stable sort, so equal downloads keep their order; an ordered list costs
/// one comparison per download.
fn arrange_by(items: &mut [Item], mode: SortMode, prefer_japanese: bool) {
    items.sort_by(|left, right| {
        compare_downloads(
            &left.catalog_entry(),
            &right.catalog_entry(),
            mode,
            prefer_japanese,
        )
    });
}

impl Library {
    /// Orders the list by `mode`.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub fn sort(&self, mode: SortMode) -> Result<(), Error> {
        let prefer_japanese = self.settings()?.japanese_title;
        let mut lists = self.lists();
        arrange_by(&mut lists.items, mode, prefer_japanese);
        lists.rebuild_index();
        Ok(())
    }

    /// Adds `item` to the list at the place the sort mode of the settings
    /// gives it. A gallery that is listed already stays as it is.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub(crate) fn insert(&self, item: Item) -> Result<(), Error> {
        let mut lists = self.lists();
        // Read under the lock: a sort stores its mode before it takes the lock,
        // so the list is not put back into an earlier order.
        let settings = self.settings()?;
        if lists.contains(item.gid()) {
            return Ok(());
        }
        lists.items.push(item);
        arrange(&mut lists.items, settings);
        lists.rebuild_index();
        Ok(())
    }

    /// Takes the download of `gallery_id` out of the list without touching the
    /// database; the rollback of an insertion.
    pub(crate) fn discard(&self, gallery_id: i64) {
        let mut lists = self.lists();
        lists.items.retain(|item| item.gid() != gallery_id);
        lists.rebuild_index();
    }

    /// The galleries the list shows for `label`, `state` (a state code, or
    /// `None` for every state) and the search text `keyword`, in list order.
    /// With `mode`, an empty `label` shows every download and `None` the
    /// downloads without a label or without artists.
    #[must_use]
    pub fn filter(
        &self,
        mode: FilterMode,
        label: Option<&str>,
        state: Option<i32>,
        keyword: &str,
    ) -> Vec<i64> {
        let matches = download_matcher(DownloadFilter {
            mode,
            label,
            state: state.unwrap_or(-1),
            keyword,
        });
        self.lists()
            .items
            .iter()
            .filter(|item| matches(&item.catalog_entry()))
            .map(Item::gid)
            .collect()
    }
}
