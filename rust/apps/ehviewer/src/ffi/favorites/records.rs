//! The records of the favorites screen's surface.

use super::super::gallery_list::{ActionsSnapshot, GalleryItem, ListBody, ListFooter, ListLayout};
use super::super::list_search::{AccountSnapshot, BarSnapshot};
use super::super::rows::RowPatch;
use super::super::version_check::VersionCheckSnapshot;

/// One favorite of the list.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FavoritesItem {
    /// The gallery as the gallery list shows it.
    pub item: GalleryItem,
    /// The note the favorite carries, when it has one.
    pub note: Option<String>,
    /// Whether the favorite is selected.
    pub checked: bool,
}

/// An action button of the favorites screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum FavoritesFab {
    /// Opens a random local favorite.
    Shuffle,
    /// Asks for a date and loads from it.
    GoTo,
    /// Loads from the start.
    Refresh,
    /// Loads the oldest favorites.
    LastPage,
    /// Selects every favorite loaded.
    SelectAll,
    /// Downloads the selection.
    Download,
    /// Deletes the selection after asking.
    Delete,
    /// Moves the selection to another category after asking where.
    Move,
    /// Checks every local favorite for newer versions.
    CheckVersions,
}

/// A row of the category sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FavoritesSheetRow {
    /// The category's number, what `pick_category` takes.
    pub category: i32,
    /// The category's name.
    pub name: String,
    /// How many favorites the category holds, as text.
    pub count: String,
    /// Whether the list shows the category.
    pub selected: bool,
}

/// A dialog the favorites screen asks.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum FavoritesDialog {
    /// A date, answered with `pick_date`.
    Date {
        /// The dialog's title.
        title: String,
        /// The first day it offers, as the UTC midnight in milliseconds since
        /// the Unix epoch.
        first_day: i64,
        /// The last day it offers, as the UTC midnight in milliseconds since
        /// the Unix epoch.
        last_day: i64,
    },
    /// Whether to delete the selection, answered with `confirm_delete`.
    ConfirmDelete {
        /// The dialog's title.
        title: String,
        /// The question.
        message: String,
    },
    /// Where to move the selection, answered with `move_to`.
    Move {
        /// The dialog's title.
        title: String,
        /// The places: the local favorites and the cloud categories.
        rows: Vec<String>,
    },
    /// Whether to delete a recorded search, answered with
    /// `EntrySearch::answer_delete`.
    DeleteSearch {
        /// The question.
        message: String,
        /// The delete button's text.
        confirm: String,
    },
}

/// What the favorites screen shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent state of the screen"
)]
pub struct FavoritesSnapshot {
    /// The list's title.
    pub title: String,
    /// The search field's hint.
    pub search_hint: String,
    /// The search bar.
    pub bar: BarSnapshot,
    /// How the list lays out its favorites.
    pub layout: ListLayout,
    /// What fills the area.
    pub body: ListBody,
    /// What follows the favorites.
    pub footer: ListFooter,
    /// The loaded favorites, first page first: those `patch` places.
    pub items: Vec<FavoritesItem>,
    /// Where `items` go in the rows the caller holds.
    pub patch: RowPatch,
    /// Whether the refresh indicator of a pull shows.
    pub refreshing: bool,
    /// How many times the list started over without a pull; the UI scrolls
    /// to the top when it changes.
    pub scroll_resets: u64,
    /// How many times the list showed another query; the UI brings the
    /// search bar back into view when it changes.
    pub search_bar_resets: u64,
    /// Whether anything is selected.
    pub selecting: bool,
    /// The action buttons, in order.
    pub fabs: Vec<FavoritesFab>,
    /// Whether the action buttons are hidden.
    pub fabs_hidden: bool,
    /// Whether the action buttons' menu is open.
    pub fabs_expanded: bool,
    /// What the button that checks for newer versions says to a screen reader.
    pub check_versions: String,
    /// The running check for newer versions.
    #[uniffi(default = None)]
    pub check: Option<VersionCheckSnapshot>,
    /// The category sheet's title.
    pub sheet_title: String,
    /// The category sheet's rows.
    pub sheet: Vec<FavoritesSheetRow>,
    /// The dialog being asked.
    pub dialog: Option<FavoritesDialog>,
    /// The message being shown.
    pub notice: Option<String>,
    /// The label question and the message of the selection's download.
    pub actions: ActionsSnapshot,
    /// The account button and its dialogs.
    pub account: AccountSnapshot,
}
