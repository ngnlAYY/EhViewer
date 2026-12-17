//! The surface of the favorites screen: the local favorites and the cloud
//! categories, their category sheet, the search, the selection and the batches.

mod convert;
mod records;

use std::sync::Arc;

use ehviewer_domain::screen::favorites::Category;
use ehviewer_screens::favorites::{FabAction, FavoritesModel};

use super::access::Access;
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

    /// What the screen shows; `None` when the entry left the stack or is not
    /// the favorites screen.
    #[must_use]
    pub fn snapshot(&self) -> Option<FavoritesSnapshot> {
        let catalog = self.access.catalog();
        let now = self.access.clock()?.now_millis();
        self.access
            .read(|model: &FavoritesModel| convert::snapshot(model, catalog, now))
    }

    /// The thumbnails of the favorites around `index`, for the loader to warm
    /// while the favorite at `index` shows.
    #[must_use]
    pub fn prefetch(&self, index: u32) -> Vec<ThumbnailKey> {
        let index = widen(index);
        self.access
            .read(|model: &FavoritesModel| {
                if index >= model.rows().len() {
                    return Vec::new();
                }
                let keys = model.prefetch(index, model.display().grid);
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

    /// The search field's text changed.
    pub fn set_search_text(&self, text: &str) {
        self.write(|model| model.set_search_text(text));
    }

    /// The keyboard's search action with the field's text.
    pub fn submit(&self, text: &str) {
        self.write(|model| model.search_submitted(text));
    }

    /// The suggestion at `row` was tapped.
    pub fn tap_suggestion(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.suggestion_tapped(row));
    }

    /// The delete button of the recorded search at `row` was tapped.
    pub fn delete_suggestion(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.suggestion_delete_tapped(row));
    }

    /// The answer to the question whether to delete a recorded search.
    pub fn answer_search_delete(&self, confirmed: bool) {
        self.write(|model| model.answer_search_delete(confirmed));
    }

    /// The search bar opened or closed.
    pub fn set_search_expanded(&self, expanded: bool) {
        self.write(|model| model.search_bar_toggled(expanded));
    }

    /// The image search button of the search bar.
    pub fn open_image_search(&self) {
        self.write(FavoritesModel::open_image_search);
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

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(FavoritesModel::dismiss_notice);
    }

    /// The label of the selection's new downloads was picked: row `0` is
    /// the default group.
    pub fn pick_download_label(&self, row: u32, remember: bool) {
        let row = widen(row);
        self.write(|model| model.actions_mut().pick_download_label(row, remember));
    }

    /// The label question was dismissed.
    pub fn dismiss_sheet(&self) {
        self.write(|model| model.actions_mut().dismiss());
    }

    /// The message of the selection's download was shown.
    pub fn dismiss_sheet_notice(&self) {
        self.write(|model| model.actions_mut().dismiss_notice());
    }

    /// The account button was tapped.
    pub fn account_tapped(&self) {
        self.write(|model| model.account_mut().tapped());
    }

    /// The sign-in question's button.
    pub fn sign_in_confirmed(&self) {
        self.write(|model| model.account_mut().sign_in_confirmed());
    }

    /// The reset button of the limits dialog.
    pub fn reset_limits(&self) {
        self.write(|model| model.account_mut().reset_tapped());
    }

    /// The account dialog was dismissed.
    pub fn dismiss_account_dialog(&self) {
        self.write(|model| model.account_mut().dismiss_dialog());
    }

    /// The message of the account button was shown.
    pub fn dismiss_account_notice(&self) {
        self.write(|model| model.account_mut().dismiss_notice());
    }
}

/// A row index the surface counts in 32 bits; an index beyond the platform's
/// range is one the model does not have.
fn widen(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}
