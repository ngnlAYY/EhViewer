//! The surface of the downloads screen.

mod convert;
mod records;

use std::sync::Arc;

use ehviewer_i18n::Str;
use ehviewer_screens::downloads::DownloadsModel;
use ehviewer_screens::env::FilterMode;

use super::access::Access;
use super::shell::Shell;

pub use records::{
    DownloadsBody, DownloadsButton, DownloadsCard, DownloadsDialog, DownloadsFab,
    DownloadsFabAction, DownloadsGroupKind, DownloadsGroupRow, DownloadsMenu, DownloadsProgress,
    DownloadsSheet, DownloadsSnapshot,
};

/// The handle of one downloads entry of the back stack.
#[derive(uniffi::Object)]
pub struct DownloadsScreen {
    access: Access,
}

impl DownloadsScreen {
    fn write<R>(&self, input: impl FnOnce(&mut DownloadsModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl DownloadsScreen {
    /// The handle of the downloads screen at entry `entry` of `shell`'s
    /// stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        let screen = Arc::new(Self {
            access: shell.access(entry),
        });
        screen.reserve_name();
        screen
    }

    /// What the screen shows; `None` when the entry left the stack or is not
    /// the downloads screen.
    #[must_use]
    pub fn snapshot(&self) -> Option<DownloadsSnapshot> {
        let catalog = self.access.catalog();
        self.access
            .read(|model: &DownloadsModel| convert::snapshot(model, catalog))
    }

    /// The card of the download `gid` was tapped: it selects while anything
    /// is selected, otherwise the reader opens.
    pub fn tap(&self, gid: i64) {
        self.write(|model| model.tap(gid));
    }

    /// The card of the download `gid` was long-pressed: it is selected.
    pub fn long_press(&self, gid: i64) {
        self.write(|model| model.long_press(gid));
    }

    /// The cover of the download `gid` was tapped, or its grid card
    /// long-pressed: its detail opens.
    pub fn open_detail(&self, gid: i64) {
        self.write(|model| model.open_detail(gid));
    }

    /// The button of the card of the download `gid` starts it.
    pub fn start(&self, gid: i64) {
        self.write(|model| model.start(gid));
    }

    /// The button of the card of the download `gid` stops it.
    pub fn stop(&self, gid: i64) {
        self.write(|model| model.stop(gid));
    }

    /// An action of the action button was tapped.
    pub fn fab(&self, action: DownloadsFabAction) {
        self.write(|model| match action {
            DownloadsFabAction::Shuffle => model.shuffle(),
            DownloadsFabAction::Sort => model.choose_sort(),
            DownloadsFabAction::Filter => model.choose_state(),
            DownloadsFabAction::SelectAll => model.select_all(),
            DownloadsFabAction::Start => model.start_selected(),
            DownloadsFabAction::Stop => model.stop_selected(),
            DownloadsFabAction::Delete => model.remove_selected(),
            DownloadsFabAction::Move => model.move_selected(),
        });
    }

    /// The action button opened or closed its menu; the selection is
    /// cleared.
    pub fn set_fab_expanded(&self, expanded: bool) {
        self.write(|model| model.toggle_menu(expanded));
    }

    /// Hides or shows the action button as the list scrolls.
    pub fn set_fab_hidden(&self, hidden: bool) {
        self.write(|model| model.set_fab_hidden(hidden));
    }

    /// Switches between the cards and the grid of covers.
    pub fn toggle_grid(&self) {
        self.write(DownloadsModel::toggle_grid);
    }

    /// The menu's start all.
    pub fn start_all(&self) {
        self.write(DownloadsModel::start_all);
    }

    /// The menu's stop all.
    pub fn stop_all(&self) {
        self.write(DownloadsModel::stop_all);
    }

    /// The menu's start all from the end of the list.
    pub fn start_all_reversed(&self) {
        self.write(DownloadsModel::start_all_reversed);
    }

    /// The menu's reset of the reading progress.
    pub fn reset_progress(&self) {
        self.write(DownloadsModel::reset_progress);
    }

    /// The confirmation to forget how far every download was read.
    pub fn confirm_reset(&self) {
        self.write(DownloadsModel::confirm_reset);
    }

    /// The search bar expanded or collapsed.
    pub fn set_search_expanded(&self, expanded: bool) {
        self.write(|model| model.set_search_expanded(expanded));
    }

    /// The text of the search field changed.
    pub fn search_text(&self, text: &str) {
        self.write(|model| model.search_text(text));
    }

    /// The keyboard's search action with the field's text.
    pub fn submit_search(&self, text: &str) {
        self.write(|model| model.submit_search(text));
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
        self.write(DownloadsModel::open_image_search);
    }

    /// The side sheet's row of every download was tapped.
    pub fn show_all(&self) {
        self.write(|model| model.select_group(Some("")));
    }

    /// The side sheet's row of the downloads without a group was tapped.
    pub fn show_ungrouped(&self) {
        self.write(|model| model.select_group(None));
    }

    /// The side sheet's row of the label or artist `name` was tapped.
    pub fn show_group(&self, name: &str) {
        self.write(|model| model.select_group(Some(name)));
    }

    /// The side sheet's button for what the list groups by.
    pub fn choose_grouping(&self) {
        self.write(DownloadsModel::choose_grouping);
    }

    /// The side sheet's button for the label new downloads use.
    pub fn choose_default_label(&self) {
        self.write(DownloadsModel::choose_default_label);
    }

    /// The side sheet's button that adds a label.
    pub fn new_label(&self) {
        self.write(DownloadsModel::new_label);
    }

    /// The button that renames the label `name`.
    pub fn rename_label(&self, name: &str) {
        self.write(|model| model.rename_label(name));
    }

    /// The label `name` was swiped away.
    pub fn delete_label(&self, name: &str) {
        self.write(|model| model.delete_label(name));
    }

    /// The label at position `from` was dragged to position `to`.
    pub fn move_label(&self, from: u32, to: u32) {
        let (from, to) = (widen(from), widen(to));
        self.write(|model| model.move_label(from, to));
    }

    /// A mode of the sort dialog was picked, with the state of its box.
    pub fn sort_picked(&self, row: u32, group: bool) {
        let row = widen(row);
        self.write(|model| model.sort_picked(row, group));
    }

    /// A state of the filter dialog was picked.
    pub fn state_picked(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.state_picked(row));
    }

    /// A grouping of the grouping dialog was picked: `0` is the labels and
    /// `1` the artists.
    pub fn grouping_picked(&self, row: u32) {
        self.write(|model| {
            model.grouping_picked(if row == 0 {
                FilterMode::Custom
            } else {
                FilterMode::Artist
            });
        });
    }

    /// The removal of the selected downloads was confirmed; `files` says
    /// whether the box to delete the files too was checked.
    pub fn confirm_remove(&self, files: bool) {
        self.write(|model| model.confirm_remove(files));
    }

    /// The label to move the selected downloads to was picked: row `0` is
    /// the default group.
    pub fn move_to(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.move_to(row));
    }

    /// The name dialog was confirmed with `text`.
    pub fn confirm_label(&self, text: &str) {
        self.reserve_name();
        self.write(|model| {
            model.label_text(text);
            model.confirm_label();
        });
    }

    /// The deletion of a label was confirmed.
    pub fn confirm_delete_label(&self) {
        self.write(DownloadsModel::confirm_delete_label);
    }

    /// A choice of the default label dialog was picked.
    pub fn default_label_picked(&self, row: u32) {
        let row = widen(row);
        self.write(|model| model.default_label_picked(row));
    }

    /// The dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.write(DownloadsModel::dismiss);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(DownloadsModel::dismiss_notice);
    }
}

impl DownloadsScreen {
    /// Tells the model the name of the default group in the shell's locale,
    /// which no label may take.
    fn reserve_name(&self) {
        let name = self.access.catalog().text(Str::DefaultDownloadLabelName);
        self.write(|model| model.set_reserved_label(name));
    }
}

/// A row or position the surface counts in 32 bits; one beyond the
/// platform's range is one the model does not have.
fn widen(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}
