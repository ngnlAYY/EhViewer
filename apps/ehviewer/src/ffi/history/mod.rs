//! The surface of the history screen: the galleries the user visited, the
//! keyword search with its bar, the clearing and a swipe's deletion.

mod convert;
mod records;

use std::sync::Arc;

use ehviewer_screens::gallery_actions::Choice;
use ehviewer_screens::history::HistoryModel;

use super::access::Access;
use super::gallery_list::GalleryAction;
use super::shell::Shell;

pub use records::{HistoryBar, HistoryBody, HistoryDialog, HistorySnapshot};

/// The handle of the history entry of the back stack.
#[derive(uniffi::Object)]
pub struct HistoryScreen {
    access: Access,
}

impl HistoryScreen {
    fn write<R>(&self, input: impl FnOnce(&mut HistoryModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl HistoryScreen {
    /// The handle of the history at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the history shows; `None` when the entry left the stack or is not
    /// the history.
    #[must_use]
    pub fn snapshot(&self) -> Option<HistorySnapshot> {
        let catalog = self.access.catalog();
        self.access
            .read(|model: &HistoryModel| convert::snapshot(model, catalog))
    }

    /// The gallery at `index` shows: the next page loads when it is close to
    /// the end.
    pub fn item_shown(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.row_shown(index));
    }

    /// The tap of the failed body.
    pub fn retry(&self) {
        self.write(HistoryModel::retry);
    }

    /// The gallery `gid` was tapped: its detail opens.
    pub fn open_item(&self, gid: i64) {
        self.write(|model| model.open(gid));
    }

    /// The gallery `gid` was long-pressed: the action sheet opens.
    pub fn long_press(&self, gid: i64) {
        self.write(|model| model.long_pressed(gid));
    }

    /// The gallery `gid` was swiped away: it leaves the history.
    pub fn dismiss_item(&self, gid: i64) {
        self.write(|model| model.dismissed(gid));
    }

    /// The clear button.
    pub fn clear_tapped(&self) {
        self.write(HistoryModel::clear_tapped);
    }

    /// The answer to the question whether to clear the history.
    pub fn answer_clear(&self, confirmed: bool) {
        self.write(|model| model.answer_clear(confirmed));
    }

    /// The bar expanded or collapsed.
    pub fn set_expanded(&self, expanded: bool) {
        self.write(|model| model.set_search_bar_expanded(expanded));
    }

    /// The field's text changed.
    pub fn text_changed(&self, text: &str) {
        self.write(|model| model.search_text_changed(text));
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

    /// The image search button.
    pub fn open_image_search(&self) {
        self.write(HistoryModel::open_image_search);
    }

    /// The message of the history was shown.
    pub fn dismiss_notice(&self) {
        self.write(HistoryModel::dismiss_notice);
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
    pub fn dismiss_sheet_notice(&self) {
        self.write(|model| model.actions_mut().dismiss_notice());
    }
}

/// A row index the surface counts in 32 bits; an index beyond the platform's
/// range is one the model does not have.
fn widen(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}
