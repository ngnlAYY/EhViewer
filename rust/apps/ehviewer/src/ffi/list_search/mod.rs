//! The surface of the search of a gallery list: the bar with its
//! suggestions, the search filter, the quick search side sheet, the account
//! button with the image limits, and the image search screen.

pub(super) mod convert;
mod image_search;
mod records;

use std::sync::Arc;

use ehviewer_screens::gallery_list::GalleryListModel;

use super::access::Access;
use super::shell::Shell;

pub use image_search::ImageSearchScreen;
pub use records::{
    AccountDialog, AccountSnapshot, AdvancedChoice, AdvancedOption, BarSnapshot, CategoryChoice,
    ImageSearchSnapshot, LimitsBody, LimitsSummary, ListSearchSnapshot, MenuChoice, QuickChoice,
    QuickSnapshot, ResetButton, SearchBarSnapshot, SearchDialog, SearchFilterSnapshot,
    SuggestionRow, SuggestionSource,
};

/// The handle of the search of one gallery list entry of the back stack.
#[derive(uniffi::Object)]
pub struct ListSearch {
    access: Access,
}

impl ListSearch {
    fn write<R>(&self, input: impl FnOnce(&mut GalleryListModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl ListSearch {
    /// The handle of the search of the gallery list at entry `entry` of
    /// `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the search shows; `None` when the entry left the stack or is not
    /// a gallery list.
    #[must_use]
    pub fn snapshot(&self) -> Option<ListSearchSnapshot> {
        let catalog = self.access.catalog();
        self.access
            .read(|model: &GalleryListModel| convert::snapshot(model, catalog))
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
        self.write(GalleryListModel::open_image_search);
    }

    /// A category chip of the filter was tapped.
    pub fn toggle_category(&self, category: i32) {
        self.write(|model| model.toggle_category(category));
    }

    /// A language of the filter was picked: an index of the menu less one,
    /// -1 for any.
    pub fn set_language(&self, language: i32) {
        self.write(|model| model.set_language(language));
    }

    /// A minimum rating was picked, by its index in the menu.
    pub fn set_rating(&self, index: i32) {
        self.write(|model| model.set_rating_index(index));
    }

    /// An advanced option's chip was tapped.
    pub fn toggle_advanced(&self, option: AdvancedOption) {
        self.write(|model| model.toggle_advanced(option.into()));
    }

    /// The page range chip was tapped.
    pub fn open_page_range(&self) {
        self.write(GalleryListModel::open_page_range);
    }

    /// The page range dialog's numbers changed.
    pub fn edit_page_range(&self, from: i32, to: i32) {
        self.write(|model| model.edit_page_range(from, to));
    }

    /// The page range dialog was confirmed.
    pub fn submit_page_range(&self) {
        self.write(GalleryListModel::submit_page_range);
    }

    /// The quick search sheet was shown.
    pub fn quick_sheet_shown(&self) {
        self.write(GalleryListModel::quick_sheet_shown);
    }

    /// The sheet's help button.
    pub fn quick_help(&self) {
        self.write(GalleryListModel::quick_help);
    }

    /// The sheet's add button, while the gallery at `first_visible` is the
    /// first the list shows.
    pub fn quick_add(&self, first_visible: u32) {
        let first_visible = widen(first_visible);
        self.write(|model| model.quick_add_tapped(first_visible));
    }

    /// The name dialog's input.
    pub fn submit_quick_name(&self, input: &str, save_progress: bool) {
        self.write(|model| model.submit_quick_name(input, save_progress));
    }

    /// The quick search at `index` was swiped away.
    pub fn quick_swiped(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.quick_delete_swiped(index));
    }

    /// The answer to the question whether to delete the swiped quick search.
    pub fn answer_quick_delete(&self, confirmed: bool) {
        self.write(|model| model.answer_quick_delete(confirmed));
    }

    /// The quick search at `index` was tapped.
    pub fn quick_tapped(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.quick_tapped(index));
    }

    /// A drag moved the quick search at `from` to `to`.
    pub fn quick_moved(&self, from: u32, to: u32) {
        let (from, to) = (widen(from), widen(to));
        self.write(|model| model.quick_moved(from, to));
    }

    /// A dialog of the search was cancelled.
    pub fn cancel_dialog(&self) {
        self.write(GalleryListModel::cancel_dialog);
    }

    /// The message of the search was shown.
    pub fn dismiss_notice(&self) {
        self.write(GalleryListModel::dismiss_notice);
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

#[cfg(test)]
mod convert_tests;
#[cfg(test)]
mod tests;
