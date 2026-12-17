//! Sorting, inserting and filtering the download list.

use ehviewer_domain::download_catalog::{
    DownloadFilter, DownloadFilterMode, DownloadSort, filter_download_catalog,
    sort_download_catalog,
};

use super::Library;
use crate::error::Error;
use crate::filter_mode::FilterMode;
use crate::item::Item;
use crate::settings::Settings;
use crate::sort_mode::SortMode;

/// Orders `items` by the sort mode of `settings`.
pub(super) fn arrange(items: &mut Vec<Item>, settings: Settings) {
    arrange_by(items, settings.sort_mode, settings.japanese_title);
}

fn arrange_by(items: &mut Vec<Item>, mode: SortMode, prefer_japanese: bool) {
    let entries: Vec<_> = items.iter().map(Item::catalog_entry).collect();
    let order = sort_download_catalog(
        &entries,
        &DownloadSort {
            field: mode.field,
            order: mode.order,
            group_by_download_label: mode.group,
            prefer_japanese_title: prefer_japanese,
        },
    );
    let mut pool = std::mem::take(items);
    *items = order
        .into_iter()
        .filter_map(|gid| {
            let at = pool.iter().position(|item| item.gid() == gid)?;
            Some(pool.swap_remove(at))
        })
        .collect();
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
    /// gives it.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub(crate) fn insert(&self, item: Item) -> Result<(), Error> {
        let settings = self.settings()?;
        let mut lists = self.lists();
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
        let entries: Vec<_> = self.lists().items.iter().map(Item::catalog_entry).collect();
        filter_download_catalog(
            &entries,
            &DownloadFilter {
                mode: DownloadFilterMode::from(mode),
                label: label.map(str::to_owned),
                state: state.unwrap_or(-1),
                keyword: keyword.to_owned(),
            },
        )
    }
}
