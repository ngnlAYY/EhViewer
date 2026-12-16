//! The records of the history screen's surface.

use super::super::gallery_list::{ActionsSnapshot, GalleryItem, ListLayout};
use super::super::list_search::SuggestionRow;

/// What fills the history's area.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum HistoryBody {
    /// The first page loads.
    Spinner,
    /// The history could not be read; a tap retries.
    Failed {
        /// The reason.
        message: String,
    },
    /// No gallery: nothing was viewed yet, or nothing matched the keyword.
    Empty {
        /// What the empty list says.
        message: String,
    },
    /// The galleries show.
    Rows,
}

/// A question the history asks.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum HistoryDialog {
    /// Whether to clear the history, answered with `answer_clear`.
    ConfirmClear {
        /// The question.
        message: String,
        /// The clear button's text.
        confirm: String,
    },
    /// Whether to delete a recorded search, answered with
    /// `answer_search_delete`.
    DeleteSearch {
        /// The question.
        message: String,
        /// The delete button's text.
        confirm: String,
    },
}

/// The search bar of the history.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct HistoryBar {
    /// Whether the bar is expanded.
    pub expanded: bool,
    /// The field's text.
    pub text: String,
    /// The suggestions of the text, in order.
    pub suggestions: Vec<SuggestionRow>,
    /// Whether the image search button replaces the clear button, because the
    /// field is empty.
    pub image_search_offered: bool,
}

/// What the history screen shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct HistorySnapshot {
    /// The bar's title.
    pub title: String,
    /// The search field's hint.
    pub search_hint: String,
    /// What fills the area.
    pub body: HistoryBody,
    /// The galleries, newest visit first.
    pub items: Vec<GalleryItem>,
    /// Whether another page loads after the last gallery.
    pub loading_more: bool,
    /// How the rows are laid out.
    pub layout: ListLayout,
    /// Whether rows animate when the list changes.
    pub animate_items: bool,
    /// The search bar.
    pub bar: HistoryBar,
    /// The dialog being asked.
    pub dialog: Option<HistoryDialog>,
    /// The message being shown.
    pub notice: Option<String>,
    /// The gallery action sheet of a long press.
    pub actions: ActionsSnapshot,
}
