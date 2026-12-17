//! The gallery list's query and action buttons.
//!
//! A list shows its query in the search field: an uploader's name quoted
//! after `uploader:`, a tag wrapped as the search bar writes it, nothing on
//! a toplist, and any other keyword as it is; a list with a category makes
//! it the search's category. Its title names What's hot, the toplist shown,
//! a tag, an uploader or the keyword; without a keyword, category or
//! advanced search, the home list (the app's name, or "Homepage" for a
//! quick search) or the subscriptions; otherwise a single category.
//!
//! A search starts a new query, kept in the subscriptions there and on the
//! home list otherwise; on a toplist or What's hot it opens as another list
//! once the search bar has closed, and anywhere else it reloads the list. A
//! toplist picked in the side sheet is remembered and loaded, the action
//! button shows again and the sheet closes.
//!
//! The action buttons: shuffle on the home, uploader and tag lists; refresh
//! everywhere; go to and last page except on What's hot. Shuffle loads from
//! a random place, refresh and a pulled list from the start. Go to asks a
//! toplist for a page, rejecting what is not a number or not one of its
//! pages, and any other list for a date. Last page loads a toplist's last
//! page, or the oldest galleries of any other list.
//!
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The query, its text and the list stay with the caller; the toplist
//! bounds are `ehviewer_domain::catalog_state`'s.

use std::fmt;

use ehviewer_domain::catalog_state::valid_toplist_page;

/// A query without a category.
const NO_CATEGORY: i32 = -1;
/// The advanced search bits when it is off.
const NO_ADVANCED_SEARCH: i32 = -1;

/// The list's mode, from the home list to the toplists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// The home list (mode 0).
    Normal,
    /// An uploader's galleries (mode 1).
    Uploader,
    /// A tag's galleries (mode 2).
    Tag,
    /// What's hot (mode 3).
    WhatsHot,
    /// An image search (mode 4).
    ImageSearch,
    /// The subscriptions (mode 5).
    Subscription,
    /// A toplist (mode 6).
    Toplist,
}

impl Mode {
    /// The mode a numeric list code names, `None` outside `0..=6`.
    #[must_use]
    pub const fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::Normal,
            1 => Self::Uploader,
            2 => Self::Tag,
            3 => Self::WhatsHot,
            4 => Self::ImageSearch,
            5 => Self::Subscription,
            6 => Self::Toplist,
            _ => return None,
        })
    }
}

/// A query's keyword: a missing keyword and an empty one differ.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Keyword {
    /// An empty keyword.
    Empty,
    /// A keyword with text; a toplist's text is the toplist's number.
    Text(String),
}

/// What the title is chosen from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Title {
    /// The query's mode.
    pub mode: Mode,
    /// The query's keyword, `None` when it has none.
    pub keyword: Option<Keyword>,
    /// The query's category bits.
    pub category: i32,
    /// The query's advanced search bits.
    pub advanced_search: i32,
    /// Whether the home list is named after the app.
    pub app_name: bool,
}

/// What happened on the list, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The list shows a query.
    QueryShown {
        /// The query's mode.
        mode: Mode,
        /// The query's keyword, `None` when it has none.
        keyword: Option<Keyword>,
        /// The query's category bits.
        category: i32,
    },
    /// The list needs its title.
    TitleShown(Title),
    /// A toplist was picked in the side sheet.
    ToplistPicked,
    /// A search was applied on a list in `mode`.
    SearchApplied {
        /// The list's mode.
        mode: Mode,
    },
    /// The action buttons are built for a list in `mode`.
    FabShown {
        /// The list's mode.
        mode: Mode,
    },
    /// The shuffle button.
    ShuffleTapped,
    /// The refresh button.
    RefreshTapped,
    /// The list was pulled down at its start.
    ListPulled,
    /// The go-to button, on a list in `mode`.
    GoToTapped {
        /// The list's mode.
        mode: Mode,
    },
    /// The page dialog's input was confirmed, with the input as a number
    /// when it is one.
    PageEntered {
        /// The input as a number.
        page: Option<i32>,
    },
    /// The page dialog closed on `page`.
    PageChosen {
        /// The chosen page.
        page: i32,
    },
    /// A date was picked.
    DateChosen,
    /// The last-page button, on a list in `mode`.
    LastPageTapped {
        /// The list's mode.
        mode: Mode,
    },
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Make the query's category the search's.
    RememberCategory,
    /// Show the keyword in the search field.
    ShowKeyword,
    /// Show the keyword quoted after `uploader:`.
    ShowUploaderKeyword,
    /// Show the keyword wrapped as a tag.
    ShowTagKeyword,
    /// Empty the search field.
    ClearSearchField,
    /// Title: What's hot.
    TitleWhatsHot,
    /// Title: the all-time toplist.
    TitleAllTime,
    /// Title: the past year's toplist.
    TitlePastYear,
    /// Title: the past month's toplist.
    TitlePastMonth,
    /// Title: yesterday's toplist.
    TitleYesterday,
    /// Title: the keyword wrapped as a tag.
    TitleTag,
    /// Title: the keyword quoted after `uploader:`.
    TitleUploader,
    /// Title: the keyword.
    TitleKeyword,
    /// Title: the app's name.
    TitleAppName,
    /// Title: "Homepage".
    TitleHomepage,
    /// Title: the subscriptions.
    TitleSubscription,
    /// Title: the query's one category.
    TitleCategory,
    /// No title: the search field's hint shows.
    NoTitle,
    /// Remember the picked toplist.
    RememberToplist,
    /// Load the picked toplist in place of the list's query.
    LoadToplist,
    /// Reload the list.
    RefreshList,
    /// Show the action button again.
    ShowFab,
    /// Close the side sheet.
    CloseSheet,
    /// Start a home list query with the search's text and filters.
    NewQuery,
    /// Start a subscriptions query with them.
    NewSubscriptionQuery,
    /// Load the new query in place of the list's.
    ReplaceQuery,
    /// Wait for the search bar to close.
    AwaitSearchBarClosed,
    /// Open the new query as another list.
    OpenList,
    /// Offer the shuffle button.
    OfferShuffle,
    /// Offer the refresh button.
    OfferRefresh,
    /// Offer the go-to button.
    OfferGoTo,
    /// Offer the last-page button.
    OfferLastPage,
    /// Load from a random place.
    ShuffleRange,
    /// Load from the start.
    ResetRange,
    /// Ask for a toplist page; report [`Action::PageEntered`] for each input
    /// confirmed and [`Action::PageChosen`] once the dialog closes.
    AskToplistPage,
    /// Ask for a date; report [`Action::DateChosen`] once one is picked.
    PickDate,
    /// Keep the dialog open and say the input is not a number.
    RejectInvalidNumber,
    /// Keep the dialog open and say the page is out of range.
    RejectOutOfRange,
    /// Close the dialog on the page.
    AcceptPage,
    /// Load the chosen toplist page.
    GoToToplistPage,
    /// Load the list from the picked date.
    SeekDate,
    /// Load the toplist's last page.
    JumpToLastToplistPage,
    /// Load the list's oldest galleries.
    JumpToOldest,
}

/// An action the list cannot have produced.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The page dialog closed on a page that is not one of the toplist's.
    PageOutOfRange(i32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageOutOfRange(page) => write!(f, "page {page} is not a toplist page"),
        }
    }
}

impl std::error::Error for Error {}

/// The effects to run for one action, in order.
///
/// # Errors
///
/// [`Error::PageOutOfRange`] when the page dialog closes on a page that is
/// not one of the toplist's.
pub fn update(action: &Action) -> Result<Vec<Effect>, Error> {
    use Effect::{
        AcceptPage, AskToplistPage, CloseSheet, GoToToplistPage, JumpToLastToplistPage,
        JumpToOldest, LoadToplist, PickDate, RefreshList, RejectInvalidNumber, RejectOutOfRange,
        RememberToplist, ResetRange, SeekDate, ShowFab, ShuffleRange,
    };
    Ok(match action {
        Action::QueryShown {
            mode,
            keyword,
            category,
        } => query_shown(*mode, keyword.as_ref(), *category),
        Action::TitleShown(title) => vec![title_effect(title)],
        Action::SearchApplied { mode } => search_applied(*mode),
        Action::FabShown { mode } => fab_shown(*mode),
        Action::ToplistPicked => vec![
            RememberToplist,
            LoadToplist,
            RefreshList,
            ShowFab,
            CloseSheet,
        ],
        Action::ShuffleTapped => vec![ShuffleRange, RefreshList],
        Action::RefreshTapped | Action::ListPulled => vec![ResetRange, RefreshList],
        Action::GoToTapped {
            mode: Mode::Toplist,
        } => vec![AskToplistPage],
        Action::GoToTapped { .. } => vec![PickDate],
        Action::PageEntered { page } => match page {
            None => vec![RejectInvalidNumber],
            Some(page) if !valid_toplist_page(*page) => vec![RejectOutOfRange],
            Some(_) => vec![AcceptPage],
        },
        Action::PageChosen { page } if valid_toplist_page(*page) => {
            vec![GoToToplistPage, RefreshList]
        }
        Action::PageChosen { page } => return Err(Error::PageOutOfRange(*page)),
        Action::DateChosen => vec![SeekDate, RefreshList],
        Action::LastPageTapped {
            mode: Mode::Toplist,
        } => vec![JumpToLastToplistPage, RefreshList],
        Action::LastPageTapped { .. } => vec![JumpToOldest, RefreshList],
    })
}

/// The search field's text, after the category when the query has one.
fn query_shown(mode: Mode, keyword: Option<&Keyword>, category: i32) -> Vec<Effect> {
    use Effect::{
        ClearSearchField, RememberCategory, ShowKeyword, ShowTagKeyword, ShowUploaderKeyword,
    };
    let mut effects = Vec::with_capacity(2);
    if category != NO_CATEGORY {
        effects.push(RememberCategory);
    }
    effects.push(match (keyword, mode) {
        (None, _) | (Some(_), Mode::Toplist) => ClearSearchField,
        (Some(_), Mode::Uploader) => ShowUploaderKeyword,
        (Some(_), Mode::Tag) => ShowTagKeyword,
        (Some(_), _) => ShowKeyword,
    });
    effects
}

/// The list's title, checked in this order.
fn title_effect(title: &Title) -> Effect {
    use Effect::{
        NoTitle, TitleAllTime, TitleAppName, TitleCategory, TitleHomepage, TitleKeyword,
        TitlePastMonth, TitlePastYear, TitleSubscription, TitleTag, TitleUploader, TitleWhatsHot,
        TitleYesterday,
    };
    if title.mode == Mode::WhatsHot {
        return TitleWhatsHot;
    }
    if let Some(Keyword::Text(text)) = &title.keyword {
        return match title.mode {
            Mode::Toplist => match text.as_str() {
                "11" => TitleAllTime,
                "12" => TitlePastYear,
                "13" => TitlePastMonth,
                "15" => TitleYesterday,
                _ => NoTitle,
            },
            Mode::Tag => TitleTag,
            Mode::Uploader => TitleUploader,
            _ => TitleKeyword,
        };
    }
    if title.category == NO_CATEGORY && title.advanced_search == NO_ADVANCED_SEARCH {
        return match title.mode {
            Mode::Normal if title.app_name => TitleAppName,
            Mode::Normal => TitleHomepage,
            Mode::Subscription => TitleSubscription,
            _ => NoTitle,
        };
    }
    if title.category.count_ones() == 1 {
        TitleCategory
    } else {
        NoTitle
    }
}

/// A search from a list in `mode`.
fn search_applied(mode: Mode) -> Vec<Effect> {
    use Effect::{
        AwaitSearchBarClosed, NewQuery, NewSubscriptionQuery, OpenList, RefreshList, ReplaceQuery,
    };
    let query = if mode == Mode::Subscription {
        NewSubscriptionQuery
    } else {
        NewQuery
    };
    if matches!(mode, Mode::Toplist | Mode::WhatsHot) {
        vec![query, AwaitSearchBarClosed, OpenList]
    } else {
        vec![query, ReplaceQuery, RefreshList]
    }
}

/// The action buttons of a list in `mode`.
fn fab_shown(mode: Mode) -> Vec<Effect> {
    use Effect::{OfferGoTo, OfferLastPage, OfferRefresh, OfferShuffle};
    let mut effects = Vec::with_capacity(4);
    if matches!(mode, Mode::Normal | Mode::Uploader | Mode::Tag) {
        effects.push(OfferShuffle);
    }
    effects.push(OfferRefresh);
    if mode != Mode::WhatsHot {
        effects.extend([OfferGoTo, OfferLastPage]);
    }
    effects
}

#[cfg(test)]
mod tests;
