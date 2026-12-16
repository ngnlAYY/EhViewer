//! What the history screen shows.

use ehviewer_domain::contracts::GalleryItemSummary;
pub use ehviewer_domain::screen::history::EmptyHint;
use ehviewer_thumbnail::request::Request;

use crate::env::Failure;
use crate::gallery_list::SearchBar;

/// What the body shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Body {
    /// The first page is loading.
    Loading,
    /// The list could not be read; a retry reads it again.
    Failed(Failure),
    /// No gallery: nothing was viewed yet, or nothing matched the keyword.
    Empty(EmptyHint),
    /// The rows.
    Rows,
}

/// The page count of a row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pages {
    /// The number of pages of the gallery.
    pub total: i32,
    /// The page the reader stopped at, counted from one, when the setting
    /// shows the progress and the gallery was read.
    pub read: Option<i32>,
}

/// One gallery of the history.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The gallery as it was last visited, with the name of its favorite
    /// category.
    pub gallery: GalleryItemSummary,
    /// The request for the gallery's cover.
    pub thumbnail: Request,
    /// The page count, when the setting shows it and the gallery has pages.
    pub pages: Option<Pages>,
}

/// A question the screen asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// Whether to clear the history.
    ConfirmClear,
    /// Whether to delete the recorded search `keyword`.
    DeleteSearch {
        /// The recorded search.
        keyword: String,
    },
}

/// A message about something that did not work.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// A page, a deletion or the clearing failed.
    Failed(Failure),
}

/// What the screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The body.
    pub body: Body,
    /// The galleries, newest visit first.
    pub rows: Vec<Row>,
    /// The keyword the list searches for; `None` pages the whole history.
    pub keyword: Option<String>,
    /// Whether another page is being read at the end of the list.
    pub loading_more: bool,
    /// The search bar.
    pub search_bar: SearchBar,
    /// Whether a swipe from the screen's edge opens the drawer.
    pub drawer_swipe: bool,
    /// The text of the search field.
    pub search_text: String,
    /// Whether rows animate when the list changes.
    pub animate_items: bool,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message being shown.
    pub notice: Option<Notice>,
    /// The gallery action sheet of a long press.
    pub actions: crate::gallery_actions::View,
}
