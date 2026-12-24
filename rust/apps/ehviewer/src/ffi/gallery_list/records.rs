//! The records of the gallery list's surface.

use super::super::appearance::CategoryColor;
use super::super::images::ThumbnailKey;
use super::super::rows::RowPatch;

/// One gallery of the list, with every text ready to display.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct GalleryItem {
    /// The gallery's identifier, the key of the row.
    pub gid: i64,
    /// The title the title setting selects.
    pub title: String,
    /// The uploader; empty for none.
    pub uploader: String,
    /// Whether the gallery is disowned, which dims the uploader.
    pub disowned: bool,
    /// The rating from zero to five; negative when unavailable.
    pub rating: f32,
    /// The category's badge.
    pub badge: CategoryColor,
    /// Whether the gallery is a favorite.
    pub favorite: bool,
    /// The favorite's name when it has one.
    pub favorite_text: Option<String>,
    /// Whether the gallery is in the download list.
    pub downloaded: bool,
    /// The gallery's language label.
    pub language: Option<String>,
    /// The page count as the list with details shows it, such as `12P`.
    pub pages: Option<String>,
    /// The page count as the thumbnail grid's badge shows it, such as `12`.
    pub badge_pages: Option<String>,
    /// The time the gallery was posted.
    pub posted: String,
    /// The thumbnail.
    pub thumbnail: ThumbnailKey,
    /// The thumbnail's width over its height, 0 when the site gave none.
    pub thumbnail_ratio: f32,
    /// What the mark of a newer version says to a screen reader; none shows no
    /// mark.
    #[uniffi(default = None)]
    pub newer: Option<String>,
}

/// What fills the list's area.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ListBody {
    /// A first load or a reload runs.
    Spinner,
    /// The first load failed.
    Failed {
        /// The reason.
        message: String,
    },
    /// The list has no gallery.
    Empty {
        /// What the empty list says.
        message: String,
    },
    /// The galleries show.
    Rows,
}

/// What follows the last gallery.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ListFooter {
    /// Nothing.
    Nothing,
    /// The page after loads.
    Loading,
    /// The page after failed to load.
    Failed {
        /// The reason.
        message: String,
        /// The text of the retry button.
        retry_text: String,
    },
}

/// An action button of the list.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ListFab {
    /// Load from a random place.
    Shuffle,
    /// Reload from the start.
    Refresh,
    /// Go to a page, or to a date.
    GoTo,
    /// Go to the last page.
    LastPage,
}

/// How the list lays out its galleries.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ListLayout {
    /// Whether the list is a grid of thumbnails.
    pub grid: bool,
    /// The number of columns of the grid.
    pub thumb_columns: u32,
    /// Whether the columns of the list with details are the wide ones.
    pub wide_columns: bool,
    /// The size setting of the thumbnail in the list with details.
    pub thumb_size: u32,
}

/// A dialog the list asks.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ListDialog {
    /// A toplist page number, answered with `submit_page`.
    Page {
        /// The dialog's title.
        title: String,
        /// The field's hint.
        hint: String,
        /// Why the last input was refused.
        error: Option<String>,
    },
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
}

/// One toplist of the side sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ToplistChoice {
    /// The keyword `pick_toplist` takes.
    pub keyword: String,
    /// The toplist's name.
    pub title: String,
    /// Whether the list shows it.
    pub selected: bool,
}

/// The toplist side sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ToplistSheet {
    /// The sheet's title.
    pub title: String,
    /// The toplists.
    pub choices: Vec<ToplistChoice>,
}

/// An action of the gallery action sheet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum GalleryAction {
    /// Reads the gallery.
    Read,
    /// Adds the gallery to the downloads.
    Download,
    /// Removes the gallery's download.
    DeleteDownload,
    /// Adds the gallery to the favorites.
    Favorite,
    /// Removes the gallery from the favorites.
    Unfavorite,
    /// Moves the gallery's download to another label.
    Move,
}

impl From<GalleryAction> for ehviewer_screens::gallery_actions::Choice {
    fn from(action: GalleryAction) -> Self {
        match action {
            GalleryAction::Read => Self::Read,
            GalleryAction::Download => Self::Download,
            GalleryAction::DeleteDownload => Self::DeleteDownload,
            GalleryAction::Favorite => Self::Favorite,
            GalleryAction::Unfavorite => Self::Unfavorite,
            GalleryAction::Move => Self::Move,
        }
    }
}

/// A row of the action menu.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ActionRow {
    /// What the row does.
    pub action: GalleryAction,
    /// The row's text.
    pub label: String,
}

/// A row of a question that lists choices.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ChoiceRow {
    /// The row's text.
    pub label: String,
    /// Whether the row is the current choice.
    pub selected: bool,
}

/// The question the gallery action sheet asks.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ActionSheet {
    /// The actions offered for the gallery.
    Menu {
        /// The gallery's title.
        title: String,
        /// The actions.
        rows: Vec<ActionRow>,
    },
    /// The label of a new download, answered with `pick_download_label`.
    DownloadLabel {
        /// The dialog's title.
        title: String,
        /// The labels, the default group first.
        rows: Vec<String>,
        /// The text of the box that remembers the label.
        remember_text: String,
    },
    /// Where to put the favorite, answered with `pick_favorite_slot`.
    FavoriteSlot {
        /// The dialog's title.
        title: String,
        /// The rows: the removal row when there is one, the local favorites
        /// and the cloud categories.
        rows: Vec<ChoiceRow>,
        /// Whether the first row is the removal row.
        removal: bool,
        /// The note field's hint.
        note_hint: String,
        /// The note the field starts with.
        note: String,
        /// The most characters of the note.
        note_limit: u32,
    },
    /// Whether to remove the download, answered with `confirm_remove`.
    ConfirmRemove {
        /// The dialog's title.
        title: String,
        /// The question.
        message: String,
        /// The text of the box that deletes the files too.
        files_text: String,
        /// Whether the box starts checked.
        files: bool,
    },
    /// The label to move the download to, answered with
    /// `pick_move_label`.
    MoveLabel {
        /// The dialog's title.
        title: String,
        /// The labels, the default group first.
        rows: Vec<String>,
    },
    /// Whether to delete the download of an earlier version after this one has
    /// finished, answered with `answer_replacement`.
    ReplaceEarlier {
        /// The dialog's title.
        title: String,
        /// The question, which names the earlier gallery.
        message: String,
        /// The button that deletes the earlier download.
        confirm: String,
        /// The button that keeps it.
        keep: String,
    },
}

/// The gallery action sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ActionsSnapshot {
    /// The question being asked.
    pub sheet: Option<ActionSheet>,
    /// The message being shown.
    pub notice: Option<String>,
}

/// What the gallery list shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent state of the list"
)]
pub struct GalleryListSnapshot {
    /// The list's title; empty when the search field's hint shows.
    pub title: String,
    /// The search field's hint.
    pub search_hint: String,
    /// How the list lays out its galleries.
    pub layout: ListLayout,
    /// What fills the area.
    pub body: ListBody,
    /// What follows the galleries.
    pub footer: ListFooter,
    /// The loaded galleries, first page first: those `patch` places.
    pub items: Vec<GalleryItem>,
    /// Where `items` go in the rows the caller holds.
    pub patch: RowPatch,
    /// Whether the refresh indicator of a pull shows.
    pub refreshing: bool,
    /// Whether the list can be pulled down.
    pub pull_offered: bool,
    /// How many times the list started over without a pull; the UI scrolls
    /// to the top when it changes.
    pub scroll_resets: u64,
    /// The action buttons, in order.
    pub fabs: Vec<ListFab>,
    /// Whether the action buttons are hidden.
    pub fabs_hidden: bool,
    /// Whether the action buttons' menu is open.
    pub fabs_expanded: bool,
    /// The dialog being asked.
    pub dialog: Option<ListDialog>,
    /// The toplist side sheet, on a toplist.
    pub toplists: Option<ToplistSheet>,
    /// The gallery action sheet of a long press.
    pub actions: ActionsSnapshot,
}
