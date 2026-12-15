//! What a gallery list shows.

mod search;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_thumbnail::request::Request;

pub use ehviewer_domain::screen::gallery_list::Mode;
pub use search::{
    AdvancedFlag, CategoryChip, NameRejection, Notice, PageRangeError, QuickRow, QuickSheet,
    SearchBar, SearchFilter, Suggestion, SuggestionKind,
};

use crate::env::LoadError;

/// One gallery of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The gallery as the site lists it.
    pub gallery: GalleryItemSummary,
    /// The request for the gallery's cover.
    pub thumbnail: Request,
}

/// The list's title.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Title {
    /// What's hot.
    WhatsHot,
    /// The all-time toplist.
    AllTime,
    /// The past year's toplist.
    PastYear,
    /// The past month's toplist.
    PastMonth,
    /// Yesterday's toplist.
    Yesterday,
    /// A tag as the search bar writes it, translated when translations are
    /// shown.
    Tag(String),
    /// An uploader, quoted after `uploader:`.
    Uploader(String),
    /// The keyword.
    Keyword(String),
    /// The application's name.
    AppName,
    /// The home list of a quick search.
    Homepage,
    /// The subscriptions.
    Subscription,
    /// The query's one category, as its bit.
    Category(i32),
    /// No title: the search field's hint shows.
    None,
}

/// A toplist the side sheet offers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToplistEntry {
    /// The toplist's keyword.
    pub keyword: &'static str,
    /// Its title.
    pub title: Title,
    /// Whether the list shows it.
    pub selected: bool,
}

/// An action button of the list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fab {
    /// Load from a random place.
    Shuffle,
    /// Reload from the start.
    Refresh,
    /// Go to a page, or to a date.
    GoTo,
    /// Go to the last page.
    LastPage,
}

/// The action buttons and whether they show.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FabBar {
    /// The buttons, in order.
    pub buttons: Vec<Fab>,
    /// Whether the buttons are hidden.
    pub hidden: bool,
    /// Whether the buttons' menu is open.
    pub expanded: bool,
}

/// Why the page dialog keeps its input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageRejection {
    /// The input is not a number.
    InvalidNumber,
    /// The number is not one of the toplist's pages.
    OutOfRange,
}

/// A dialog the list asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// A toplist page number, answered with `submit_page`.
    Page {
        /// The page the toplist is on, counted from one.
        current: i32,
        /// How many pages the toplist has.
        pages: i32,
        /// Why the last input was refused.
        rejection: Option<PageRejection>,
    },
    /// A date, answered with `pick_date`.
    Date,
    /// The page range of the search filter, edited with `edit_page_range`
    /// and answered with `submit_page_range`.
    PageRange {
        /// The minimum page count, 0 for none.
        from: i32,
        /// The maximum page count, 0 for none.
        to: i32,
        /// Why the range cannot be used.
        error: Option<PageRangeError>,
    },
    /// What a quick search keeps.
    QuickSearchHelp,
    /// The name of a new quick search, answered with `submit_quick_name`.
    QuickSearchName {
        /// The name the dialog starts with.
        initial: String,
        /// Whether the save-progress box starts checked.
        save_progress: bool,
        /// Why the last input was refused.
        rejection: Option<NameRejection>,
    },
    /// Whether to delete a quick search, answered with
    /// `answer_quick_delete`.
    DeleteQuickSearch {
        /// The quick search's name.
        name: String,
    },
    /// Whether to delete a recorded search, answered with
    /// `answer_search_delete`.
    DeleteSearch {
        /// The recorded search.
        keyword: String,
    },
}

/// What fills the list's area.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Body {
    /// A first load or a reload that is not a pull runs.
    Spinner,
    /// The first load or the reload failed.
    Failed(LoadError),
    /// The list loaded and has no gallery.
    Empty,
    /// The rows.
    Rows,
}

/// What follows the last row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Footer {
    /// Nothing.
    None,
    /// The page after loads.
    Loading,
    /// The page after failed to load; `retry` loads it again.
    Failed(LoadError),
}

/// The search bar's hint: the site the search goes to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchHint {
    /// The public site.
    EHentai,
    /// The restricted site.
    ExHentai,
}

/// What the list shows, apart from its rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The list's mode.
    pub mode: Mode,
    /// The title.
    pub title: Title,
    /// The search field's text.
    pub search_text: String,
    /// The search field's hint.
    pub search_hint: SearchHint,
    /// How many rows are loaded.
    pub row_count: usize,
    /// What fills the area.
    pub body: Body,
    /// What follows the rows.
    pub footer: Footer,
    /// Whether the refresh indicator of a pull shows.
    pub refreshing: bool,
    /// Whether the list can be pulled down.
    pub pull_offered: bool,
    /// How many times the list started over from its first page without a
    /// pull; the renderer scrolls to the top when the number changes.
    pub scroll_resets: u64,
    /// The action buttons.
    pub fabs: FabBar,
    /// The dialog being asked.
    pub dialog: Option<Dialog>,
    /// The toplists of the side sheet, on a toplist.
    pub toplists: Option<Vec<ToplistEntry>>,
    /// The search bar.
    pub search_bar: SearchBar,
    /// The search filter.
    pub filter: SearchFilter,
    /// The quick search sheet.
    pub quick_searches: QuickSheet,
    /// The message being shown.
    pub notice: Option<Notice>,
    /// The gallery action sheet of a long press.
    pub actions: crate::gallery_actions::View,
}
