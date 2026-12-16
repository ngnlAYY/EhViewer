//! What the favorites screen shows.

use ehviewer_domain::screen::favorites::Category;

use crate::env::Failure;
use crate::gallery_actions;
use crate::gallery_list::{Body, Footer, Row};
use crate::search_bar::SearchBar;

/// What a list or a row of the category sheet is named after.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Name {
    /// The local favorites; the renderer gives the name.
    Local,
    /// Every cloud favorite; the renderer gives the name.
    Cloud,
    /// A cloud category, by the name the site gave it.
    Category(String),
}

/// The title of the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Title {
    /// What the list is named after.
    pub name: Name,
    /// The keyword the title names, when the query has one.
    pub keyword: Option<String>,
}

/// The search bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Search {
    /// Whether the bar is expanded, and its suggestions.
    pub bar: SearchBar,
    /// The text of the field.
    pub text: String,
    /// What the field's hint names.
    pub hint: Name,
    /// Whether a search runs on the device.
    pub locally: bool,
}

/// One favorite of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The gallery and its cover request.
    pub row: Row,
    /// Whether the gallery is selected.
    pub checked: bool,
}

/// An action button.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FabAction {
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
}

/// The action buttons and their menu.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FabBar {
    /// The buttons, in order.
    pub actions: Vec<FabAction>,
    /// Whether the buttons are out of sight.
    pub hidden: bool,
    /// Whether the menu is open.
    pub expanded: bool,
}

/// A row of the category sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SheetRow {
    /// The category the row picks.
    pub category: Category,
    /// The category's name.
    pub name: Name,
    /// How many favorites the category holds.
    pub count: usize,
    /// Whether the list shows the category.
    pub selected: bool,
}

/// A place a selection can be moved to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Destination {
    /// The category.
    pub category: Category,
    /// Its name.
    pub name: Name,
}

/// A dialog the screen asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// A date, answered with `pick_date`.
    Date,
    /// Whether to delete the favorites taken from the selection, answered
    /// with `confirm_delete`.
    ConfirmDelete {
        /// How many favorites.
        count: usize,
    },
    /// Where to move the favorites taken from the selection, answered with
    /// `move_to` by the index of the row.
    Move {
        /// The places, in order.
        destinations: Vec<Destination>,
    },
    /// Whether to delete the recorded search `keyword`, answered with
    /// `answer_search_delete`.
    DeleteSearch {
        /// The recorded search.
        keyword: String,
    },
}

/// A message about an action that failed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// A batch failed.
    Failed(Failure),
}

/// What moves the list's position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    /// Whether the list keeps its place when it reloads; otherwise the
    /// renderer scrolls to the top when `scroll_resets` changes.
    pub keep_on_refresh: bool,
    /// How many times the list started over without a pull.
    pub scroll_resets: u64,
    /// How many times the list showed another query; the renderer brings the
    /// search bar back into view when the number changes.
    pub search_bar_resets: u64,
}

/// What the screen shows, apart from the rows' covers.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The title.
    pub title: Title,
    /// The search bar.
    pub search: Search,
    /// What fills the list's area.
    pub body: Body,
    /// What follows the rows.
    pub footer: Footer,
    /// The loaded favorites.
    pub entries: Vec<Entry>,
    /// Whether the refresh indicator of a pull shows.
    pub refreshing: bool,
    /// How the list's position follows a reload and a new query.
    pub position: Position,
    /// Whether anything is selected.
    pub selecting: bool,
    /// Whether the drawer can be swiped open.
    pub drawer_swipe: bool,
    /// The action buttons.
    pub fab: FabBar,
    /// The category sheet.
    pub sheet: Vec<SheetRow>,
    /// The dialog being asked.
    pub dialog: Option<Dialog>,
    /// The message being shown.
    pub notice: Option<Notice>,
    /// The label question and the message of the selection's download.
    pub actions: gallery_actions::View,
}
