//! The surface of the history screen: the galleries the user visited, the
//! keyword search with its bar, the clearing and a swipe's deletion.

mod convert;
mod records;

use std::sync::Arc;

use ehviewer_screens::history::HistoryModel;

use super::access::{Access, widen};
use super::shell::Shell;

pub use records::{HistoryBody, HistoryDialog, HistorySnapshot};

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

    /// What the history shows to a caller that holds the rows at revision
    /// `held`, 0 for none; `None` when the entry left the stack or is not the
    /// history.
    #[must_use]
    pub fn snapshot(&self, held: u64) -> Option<HistorySnapshot> {
        self.access
            .snapshot_rows(held, |model: &HistoryModel, catalog, _, held| {
                convert::snapshot(model, catalog, held)
            })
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

    /// The button that checks every gallery of the history for newer
    /// versions.
    pub fn check_versions(&self) {
        self.write(HistoryModel::check_versions);
    }

    /// Stops the check for newer versions.
    pub fn cancel_version_check(&self) {
        self.write(HistoryModel::cancel_version_check);
    }

    /// The message of the history was shown.
    pub fn dismiss_notice(&self) {
        self.write(HistoryModel::dismiss_notice);
    }
}

#[cfg(test)]
mod tests;
