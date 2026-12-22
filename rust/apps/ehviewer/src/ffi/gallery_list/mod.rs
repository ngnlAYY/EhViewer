//! The surface of the gallery list screens: the home list, the
//! subscriptions, What's hot, the toplists and the lists a link or a search
//! opens.

pub(super) mod convert;
mod records;

use std::sync::Arc;

use ehviewer_screens::gallery_list::{Fab, GalleryListModel};

use super::access::{Access, widen};
use super::images::ThumbnailKey;
use super::shell::Shell;

pub(super) use convert::{actions_snapshot, gallery_item, thumbnail};
pub use records::{
    ActionRow, ActionSheet, ActionsSnapshot, ChoiceRow, GalleryAction, GalleryItem,
    GalleryListSnapshot, ListBody, ListDialog, ListFab, ListFooter, ListLayout, ToplistChoice,
    ToplistSheet,
};

/// The handle of one gallery list entry of the back stack.
#[derive(uniffi::Object)]
pub struct GalleryList {
    access: Access,
}

impl GalleryList {
    fn write<R>(&self, input: impl FnOnce(&mut GalleryListModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl GalleryList {
    /// The handle of the gallery list at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the list shows to a caller that holds the rows at revision
    /// `held`, 0 for none; `None` when the entry left the stack or is not a
    /// gallery list.
    #[must_use]
    pub fn snapshot(&self, held: u64) -> Option<GalleryListSnapshot> {
        self.access
            .snapshot_rows(held, |model: &GalleryListModel, catalog, clock, held| {
                clock.map(|clock| convert::snapshot(model, catalog, clock.now_millis(), held))
            })
            .flatten()
    }

    /// The thumbnails of the galleries around `index`, for the loader to warm
    /// while the gallery at `index` shows.
    #[must_use]
    pub fn prefetch(&self, index: u32) -> Vec<ThumbnailKey> {
        let index = widen(index);
        self.access
            .read(|model: &GalleryListModel| {
                let rows = model.rows();
                model
                    .prefetch(index, model.display().grid)
                    .into_iter()
                    .filter_map(|index| rows.get(index))
                    .map(|row| convert::thumbnail(&row.gallery))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The gallery at `index` shows: pages before or after the loaded ones
    /// load when it is close to their edge.
    pub fn item_shown(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.item_shown(index));
    }

    /// The retry button or the tap of a failed load.
    pub fn retry(&self) {
        self.write(GalleryListModel::retry);
    }

    /// The list was pulled down.
    pub fn pull(&self) {
        self.write(GalleryListModel::pull);
    }

    /// The gallery at `index` was tapped: its detail opens.
    pub fn open_item(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.open(index));
    }

    /// The gallery at `index` was long-pressed: the action sheet opens.
    pub fn long_press(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.long_pressed(index));
    }

    /// The toplist `keyword` was picked in the side sheet.
    pub fn pick_toplist(&self, keyword: &str) {
        self.write(|model| model.pick_toplist(keyword));
    }

    /// An action button was tapped.
    pub fn fab(&self, fab: ListFab) {
        self.write(|model| {
            model.fab_tapped(match fab {
                ListFab::Shuffle => Fab::Shuffle,
                ListFab::Refresh => Fab::Refresh,
                ListFab::GoTo => Fab::GoTo,
                ListFab::LastPage => Fab::LastPage,
            });
        });
    }

    /// Hides or shows the action buttons.
    pub fn set_fabs_hidden(&self, hidden: bool) {
        self.write(|model| model.set_fab_hidden(hidden));
    }

    /// Opens or closes the action buttons' menu.
    pub fn set_fabs_expanded(&self, expanded: bool) {
        self.write(|model| model.set_fab_expanded(expanded));
    }

    /// The page dialog's input was confirmed.
    pub fn submit_page(&self, input: &str) {
        self.write(|model| model.submit_page(input));
    }

    /// The date dialog's pick, as `yyyy-MM-dd`.
    pub fn pick_date(&self, date: &str) {
        self.write(|model| model.pick_date(date));
    }

    /// The page or date dialog was cancelled.
    pub fn cancel_dialog(&self) {
        self.write(GalleryListModel::cancel_dialog);
    }
}

#[cfg(test)]
mod convert_tests;
#[cfg(test)]
pub(super) mod tests;
