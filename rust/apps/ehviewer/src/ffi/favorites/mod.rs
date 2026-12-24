//! The surface of the favorites screen: the local favorites and the cloud
//! categories, their category sheet, the search, the selection and the batches.

mod convert;
mod records;

use std::sync::Arc;

use ehviewer_screen_rules::favorites::Category;
use ehviewer_screens::favorites::{FabAction, FavoritesModel};

use super::access::{Access, widen};
use super::gallery_list::thumbnail;
use super::images::ThumbnailKey;
use super::shell::Shell;

pub use records::{
    FavoritesDialog, FavoritesFab, FavoritesItem, FavoritesSheetRow, FavoritesSnapshot,
};

/// The handle of one favorites entry of the back stack.
#[derive(uniffi::Object)]
pub struct FavoritesScreen {
    access: Access,
}

impl FavoritesScreen {
    fn write<R>(&self, input: impl FnOnce(&mut FavoritesModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl FavoritesScreen {
    /// The handle of the favorites screen at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the screen shows to a caller that holds the rows at revision
    /// `held`, 0 for none; `None` when the entry left the stack or is not
    /// the favorites screen.
    #[must_use]
    pub fn snapshot(&self, held: u64) -> Option<FavoritesSnapshot> {
        self.access
            .snapshot_rows(held, |model: &FavoritesModel, catalog, clock, held| {
                clock.map(|clock| convert::snapshot(model, catalog, clock.now_millis(), held))
            })
            .flatten()
    }

    /// The thumbnails of the favorites around `index`, for the loader to warm
    /// while the favorite at `index` shows.
    #[must_use]
    pub fn prefetch(&self, index: u32) -> Vec<ThumbnailKey> {
        let index = widen(index);
        self.access
            .read(|model: &FavoritesModel| {
                let rows = model.rows();
                model
                    .prefetch(index, model.display().grid)
                    .into_iter()
                    .filter_map(|index| rows.get(index))
                    .map(|row| thumbnail(&row.gallery))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The favorite at `index` shows: the page after the loaded ones loads
    /// when it is close to their edge.
    pub fn item_shown(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.item_shown(index));
    }

    /// The retry button or the tap of a failed load.
    pub fn retry(&self) {
        self.write(FavoritesModel::retry);
    }

    /// The list was pulled down.
    pub fn pull(&self) {
        self.write(FavoritesModel::pull);
    }

    /// The favorite with gallery `gid` was tapped: it selects or deselects
    /// while anything is selected, otherwise its detail opens.
    pub fn tap(&self, gid: i64) {
        self.write(|model| model.tap(gid));
    }

    /// The favorite with gallery `gid` was long-pressed: it is selected.
    pub fn long_press(&self, gid: i64) {
        self.write(|model| model.long_press(gid));
    }

    /// The category sheet opens: the names and counts are read again.
    pub fn sheet_opened(&self) {
        self.write(FavoritesModel::sheet_opened);
    }

    /// The category `category` (its number) was picked in the sheet.
    pub fn pick_category(&self, category: i32) {
        if let Some(category) = Category::from_id(category) {
            self.write(|model| model.pick_category(category));
        }
    }

    /// An action button was tapped.
    pub fn fab(&self, fab: FavoritesFab) {
        self.write(|model| {
            model.fab_tapped(match fab {
                FavoritesFab::Shuffle => FabAction::Shuffle,
                FavoritesFab::GoTo => FabAction::GoTo,
                FavoritesFab::Refresh => FabAction::Refresh,
                FavoritesFab::LastPage => FabAction::LastPage,
                FavoritesFab::SelectAll => FabAction::SelectAll,
                FavoritesFab::Download => FabAction::Download,
                FavoritesFab::Delete => FabAction::Delete,
                FavoritesFab::Move => FabAction::Move,
                FavoritesFab::CheckVersions => FabAction::CheckVersions,
            });
        });
    }

    /// Hides or shows the action buttons.
    pub fn set_fabs_hidden(&self, hidden: bool) {
        self.write(|model| model.set_fab_hidden(hidden));
    }

    /// Opens or closes the action buttons' menu.
    pub fn set_fabs_expanded(&self, expanded: bool) {
        self.write(|model| model.toggle_menu(expanded));
    }

    /// The date dialog's pick, as `yyyy-MM-dd`.
    pub fn pick_date(&self, date: &str) {
        self.write(|model| model.pick_date(date));
    }

    /// The delete question was confirmed.
    pub fn confirm_delete(&self) {
        self.write(FavoritesModel::confirm_delete);
    }

    /// Row `row` of the move dialog was picked.
    pub fn move_to(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.move_to(row));
    }

    /// The dialog was cancelled.
    pub fn cancel_dialog(&self) {
        self.write(FavoritesModel::cancel_dialog);
    }

    /// Stops the check for newer versions.
    pub fn cancel_version_check(&self) {
        self.write(FavoritesModel::cancel_version_check);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(FavoritesModel::dismiss_notice);
    }
}

#[cfg(test)]
mod tests;
