//! The surface of the search bar of a list screen.

use std::sync::Arc;

use ehviewer_screens::search_bar::Searching;

use super::access::{Access, widen};
use super::shell::Shell;

/// The inputs of the search bar of one entry: the gallery lists, the
/// favorites, the history and the downloads have one. An entry without a bar
/// ignores them.
#[derive(uniffi::Object)]
pub struct EntrySearch {
    access: Access,
}

impl EntrySearch {
    fn write(&self, input: impl FnOnce(&mut dyn Searching)) {
        self.access.write_model(|model| {
            if let Some(search) = model.search() {
                input(search);
            }
        });
    }
}

#[uniffi::export]
impl EntrySearch {
    /// The search bar of entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The field's text changed.
    pub fn set_text(&self, text: &str) {
        self.write(|search| search.search_text_changed(text));
    }

    /// The keyboard's search action with the field's text.
    pub fn submit(&self, text: &str) {
        self.write(|search| search.search_submitted(text));
    }

    /// The suggestion at `row` was tapped.
    pub fn tap_suggestion(&self, row: u32) {
        let row = widen(row);
        self.write(|search| search.suggestion_tapped(row));
    }

    /// The delete button of the recorded search at `row` was tapped.
    pub fn delete_suggestion(&self, row: u32) {
        let row = widen(row);
        self.write(|search| search.suggestion_delete_tapped(row));
    }

    /// The answer to the question whether to delete a recorded search.
    pub fn answer_delete(&self, confirmed: bool) {
        self.write(|search| search.answer_search_delete(confirmed));
    }

    /// The bar expanded or collapsed.
    pub fn set_expanded(&self, expanded: bool) {
        self.write(|search| search.set_search_expanded(expanded));
    }

    /// The image search button of the bar.
    pub fn open_image_search(&self) {
        self.write(|search| search.open_image_search());
    }
}
