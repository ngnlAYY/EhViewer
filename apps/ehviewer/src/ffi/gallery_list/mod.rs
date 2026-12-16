//! The surface of the gallery list screens: the home list, the
//! subscriptions, What's hot, the toplists and the lists a link or a search
//! opens.

pub(super) mod convert;
mod records;

use std::sync::Arc;

use ehviewer_screens::gallery_actions::Choice;
use ehviewer_screens::gallery_list::{Fab, GalleryListModel};

use super::access::Access;
use super::images::ThumbnailKey;
use super::shell::Shell;

pub(super) use convert::{actions_snapshot, gallery_item, sheet as action_sheet};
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

    /// What the list shows; `None` when the entry left the stack or is not a
    /// gallery list.
    #[must_use]
    pub fn snapshot(&self) -> Option<GalleryListSnapshot> {
        let catalog = self.access.catalog();
        let now = self.access.clock()?.now_millis();
        self.access
            .read(|model: &GalleryListModel| convert::snapshot(model, catalog, now))
    }

    /// The thumbnails of the galleries around `index`, for the loader to warm
    /// while the gallery at `index` shows.
    #[must_use]
    pub fn prefetch(&self, index: u32) -> Vec<ThumbnailKey> {
        let index = widen(index);
        self.access
            .read(|model: &GalleryListModel| {
                if index >= model.rows().len() {
                    return Vec::new();
                }
                let grid = model.display().grid;
                let keys = model.prefetch(index, grid);
                model
                    .rows()
                    .iter()
                    .filter(|row| keys.contains(&row.thumbnail))
                    .map(|row| ThumbnailKey {
                        key: row.gallery.thumbnail_key.clone(),
                        gid: row.gallery.gallery_id,
                    })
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

    /// Shows the list as a grid of thumbnails or as galleries with their
    /// details, and stores the choice.
    pub fn set_grid(&self, grid: bool) {
        self.write(|model| model.set_grid(grid));
    }

    /// An action of the gallery action menu was picked.
    pub fn pick_action(&self, action: GalleryAction) {
        let choice = match action {
            GalleryAction::Read => Choice::Read,
            GalleryAction::Download => Choice::Download,
            GalleryAction::DeleteDownload => Choice::DeleteDownload,
            GalleryAction::Favorite => Choice::Favorite,
            GalleryAction::Unfavorite => Choice::Unfavorite,
            GalleryAction::Move => Choice::Move,
        };
        self.write(|model| model.actions_mut().pick(choice));
    }

    /// The label of a new download was picked: row `0` is the default group.
    pub fn pick_download_label(&self, row: u32, remember: bool) {
        let row = widen(row);
        self.write(|model| model.actions_mut().pick_download_label(row, remember));
    }

    /// The row of the favorite question was picked, with the note typed there.
    pub fn pick_favorite_slot(&self, row: u32, note: &str) {
        let row = widen(row);
        self.write(|model| model.actions_mut().pick_favorite_slot(row, note));
    }

    /// The removal of the download was confirmed; `files` says whether the
    /// box to delete the files too was checked.
    pub fn confirm_remove(&self, files: bool) {
        self.write(|model| model.actions_mut().confirm_remove(files));
    }

    /// The label to move the download to was picked: row `0` is the default
    /// group.
    pub fn pick_move_label(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.actions_mut().pick_move_label(row));
    }

    /// The question of the action sheet was dismissed.
    pub fn dismiss_sheet(&self) {
        self.write(|model| model.actions_mut().dismiss());
    }

    /// The message of the action sheet was shown.
    pub fn dismiss_notice(&self) {
        self.write(|model| model.actions_mut().dismiss_notice());
    }
}

/// A row or gallery index the surface counts in 32 bits; an index beyond the
/// platform's range is one the model does not have.
fn widen(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod convert_tests;
#[cfg(test)]
pub(super) mod tests;
