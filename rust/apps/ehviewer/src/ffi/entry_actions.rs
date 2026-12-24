//! The surface of the gallery action sheet of a screen.

use std::sync::Arc;

use ehviewer_screens::gallery_actions::GalleryActions;

use super::access::{Access, widen};
use super::gallery_list::GalleryAction;
use super::shell::Shell;

/// The inputs of the gallery action sheet of one entry. An entry without a
/// sheet ignores them.
#[derive(uniffi::Object)]
pub struct EntryActions {
    access: Access,
}

impl EntryActions {
    fn write(&self, input: impl FnOnce(&mut GalleryActions)) {
        self.access.write_model(|model| {
            if let Some(actions) = model.actions() {
                input(actions);
            }
        });
    }
}

#[uniffi::export]
impl EntryActions {
    /// The action sheet of entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// An action of the gallery action menu was picked.
    pub fn pick(&self, action: GalleryAction) {
        self.write(|actions| actions.pick(action.into()));
    }

    /// The label of a new download was picked: row `0` is the default group.
    pub fn pick_download_label(&self, row: u32, remember: bool) {
        let row = widen(row);
        self.write(|actions| actions.pick_download_label(row, remember));
    }

    /// The row of the favorite question was picked, with the note typed there.
    pub fn pick_favorite_slot(&self, row: u32, note: &str) {
        let row = widen(row);
        self.write(|actions| actions.pick_favorite_slot(row, note));
    }

    /// The removal of the download was confirmed; `files` says whether the
    /// box to delete the files too was checked.
    pub fn confirm_remove(&self, files: bool) {
        self.write(|actions| actions.confirm_remove(files));
    }

    /// The label to move the download to was picked: row `0` is the default
    /// group.
    pub fn pick_move_label(&self, row: u32) {
        let row = widen(row);
        self.write(|actions| actions.pick_move_label(row));
    }

    /// The question about the download of an earlier version was answered:
    /// with `delete` it and its files go once the newer one has finished.
    pub fn answer_replacement(&self, delete: bool) {
        self.write(|actions| actions.answer_replacement(delete));
    }

    /// The question of the sheet was dismissed.
    pub fn dismiss(&self) {
        self.write(GalleryActions::dismiss);
    }

    /// The message of the sheet was shown.
    pub fn dismiss_notice(&self) {
        self.write(GalleryActions::dismiss_notice);
    }
}
