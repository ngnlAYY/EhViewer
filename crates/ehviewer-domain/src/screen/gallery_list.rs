//! The gallery list's query: the original `GalleryListScreen.kt`.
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
//! Nothing is kept between steps: each request carries the facts its step
//! reads. The query, its text and the list stay on Android; the toplist
//! bounds are `ehviewer_domain::catalog_state`'s.

use serde::{Deserialize, Serialize};

use crate::catalog_state::valid_toplist_page;
use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "galleryList";
/// The largest request accepted, in CBOR bytes: a toplist's keyword comes
/// from an address, so it gets the room the catalog gives a text.
pub const MAX_REQUEST_BYTES: usize = 16 * 1024;
const INVALID_REQUEST: &str = "Invalid gallery list request";
/// The list modes `ListUrlBuilder` knows, from the home list to the
/// toplists.
const LIST_MODES: std::ops::RangeInclusive<i32> = 0..=6;
const NORMAL: i32 = 0;
const UPLOADER: i32 = 1;
const TAG: i32 = 2;
const WHATS_HOT: i32 = 3;
const SUBSCRIPTION: i32 = 5;
const TOPLIST: i32 = 6;
/// `EhUtils.NONE`: a query without a category.
const NO_CATEGORY: i32 = -1;
/// `ListUrlBuilder`'s advanced search when it is off.
const NO_ADVANCED_SEARCH: i32 = -1;

/// What happened on the list, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GalleryListAction {
    /// The list shows a query: its `mode`, `keyword` and `category`.
    QueryShown,
    /// The list needs its title: the query's `mode`, `keyword`, `toplist`,
    /// `category` and `advancedSearch`, and whether the home list is named
    /// after the app (`appName`).
    TitleShown,
    /// A toplist was picked in the side sheet.
    ToplistPicked,
    /// A search was applied on a list in `mode`.
    SearchApplied,
    /// The action buttons are built for a list in `mode`.
    FabShown,
    /// The shuffle button.
    ShuffleTapped,
    /// The refresh button.
    RefreshTapped,
    /// The list was pulled down at its start.
    ListPulled,
    /// The go-to button, on a list in `mode`.
    GoToTapped,
    /// The page dialog's input was confirmed, with its `page` when it is a
    /// number.
    PageEntered,
    /// The page dialog closed on `page`.
    PageChosen,
    /// A date was picked.
    DateChosen,
    /// The last-page button, on a list in `mode`.
    LastPageTapped,
}

/// Whether a query has a keyword, and whether it has text: the original
/// treats a missing keyword and an empty one differently.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ListKeyword {
    /// An empty keyword.
    Empty,
    /// A keyword with text.
    Text,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryListRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: GalleryListAction,
    /// The list's mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<i32>,
    /// `queryShown`, `titleShown`: the query's keyword, absent when it has
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<ListKeyword>,
    /// `titleShown` on a toplist with a keyword: the keyword, which names
    /// the toplist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toplist: Option<String>,
    /// `queryShown`, `titleShown`: the query's category bits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<i32>,
    /// `titleShown`: the query's advanced search bits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advanced_search: Option<i32>,
    /// `titleShown`: whether the home list is named after the app.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub app_name: bool,
    /// `pageEntered`: the input as a number, when it is one;
    /// `pageChosen`: the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<i32>,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GalleryListEffect {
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
    /// Ask for a toplist page; report `pageEntered` for each input
    /// confirmed and `pageChosen` once the dialog closes.
    AskToplistPage,
    /// Ask for a date; report `dateChosen` once one is picked.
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

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryListPlan {
    /// What Android runs, in order.
    pub effects: Vec<GalleryListEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &GalleryListRequest) -> ApiEnvelope<GalleryListPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// Whether `request` carries only the facts its action reads.
fn carries_only_its_facts(request: &GalleryListRequest) -> bool {
    use GalleryListAction::{
        FabShown, GoToTapped, LastPageTapped, PageChosen, PageEntered, QueryShown, SearchApplied,
        TitleShown,
    };
    let action = request.action;
    let mode_read = matches!(
        action,
        QueryShown | TitleShown | SearchApplied | FabShown | GoToTapped | LastPageTapped
    );
    let query_read = matches!(action, QueryShown | TitleShown);
    let toplist_read = action == TitleShown
        && request.mode == Some(TOPLIST)
        && request.keyword == Some(ListKeyword::Text);
    request
        .mode
        .map_or(!mode_read, |mode| mode_read && LIST_MODES.contains(&mode))
        && (query_read || request.keyword.is_none())
        && request.category.is_some() == query_read
        && request.advanced_search.is_some() == (action == TitleShown)
        && (action == TitleShown || !request.app_name)
        && request.toplist.is_some() == toplist_read
        && (matches!(action, PageEntered | PageChosen) || request.page.is_none())
}

fn plan(request: &GalleryListRequest) -> Option<GalleryListPlan> {
    use GalleryListAction as Action;
    use GalleryListEffect::{
        AcceptPage, AskToplistPage, CloseSheet, GoToToplistPage, JumpToLastToplistPage,
        JumpToOldest, LoadToplist, PickDate, RefreshList, RejectInvalidNumber, RejectOutOfRange,
        RememberToplist, ResetRange, SeekDate, ShowFab, ShuffleRange,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::QueryShown => query_shown(request)?,
        Action::TitleShown => vec![title(request)?],
        Action::SearchApplied => search_applied(request.mode?),
        Action::FabShown => fab_shown(request.mode?),
        Action::ToplistPicked => {
            vec![
                RememberToplist,
                LoadToplist,
                RefreshList,
                ShowFab,
                CloseSheet,
            ]
        }
        Action::ShuffleTapped => vec![ShuffleRange, RefreshList],
        Action::RefreshTapped | Action::ListPulled => vec![ResetRange, RefreshList],
        Action::GoToTapped if request.mode? == TOPLIST => vec![AskToplistPage],
        Action::GoToTapped => vec![PickDate],
        Action::PageEntered => match request.page {
            None => vec![RejectInvalidNumber],
            Some(page) if !valid_toplist_page(page) => vec![RejectOutOfRange],
            Some(_) => vec![AcceptPage],
        },
        Action::PageChosen if valid_toplist_page(request.page?) => {
            vec![GoToToplistPage, RefreshList]
        }
        Action::PageChosen => return None,
        Action::DateChosen => vec![SeekDate, RefreshList],
        Action::LastPageTapped if request.mode? == TOPLIST => {
            vec![JumpToLastToplistPage, RefreshList]
        }
        Action::LastPageTapped => vec![JumpToOldest, RefreshList],
    };
    Some(GalleryListPlan { effects })
}

/// The search field's text, after the category when the query has one.
fn query_shown(request: &GalleryListRequest) -> Option<Vec<GalleryListEffect>> {
    use GalleryListEffect::{
        ClearSearchField, RememberCategory, ShowKeyword, ShowTagKeyword, ShowUploaderKeyword,
    };
    let mut effects = Vec::with_capacity(2);
    if request.category? != NO_CATEGORY {
        effects.push(RememberCategory);
    }
    effects.push(match (request.keyword, request.mode?) {
        (None, _) | (Some(_), TOPLIST) => ClearSearchField,
        (Some(_), UPLOADER) => ShowUploaderKeyword,
        (Some(_), TAG) => ShowTagKeyword,
        (Some(_), _) => ShowKeyword,
    });
    Some(effects)
}

/// The list's title, in the original's order of checks.
fn title(request: &GalleryListRequest) -> Option<GalleryListEffect> {
    use GalleryListEffect::{
        NoTitle, TitleAllTime, TitleAppName, TitleCategory, TitleHomepage, TitleKeyword,
        TitlePastMonth, TitlePastYear, TitleSubscription, TitleTag, TitleUploader, TitleWhatsHot,
        TitleYesterday,
    };
    let mode = request.mode?;
    let category = request.category?;
    if mode == WHATS_HOT {
        return Some(TitleWhatsHot);
    }
    if request.keyword == Some(ListKeyword::Text) {
        return Some(match mode {
            TOPLIST => match request.toplist.as_deref()? {
                "11" => TitleAllTime,
                "12" => TitlePastYear,
                "13" => TitlePastMonth,
                "15" => TitleYesterday,
                _ => NoTitle,
            },
            TAG => TitleTag,
            UPLOADER => TitleUploader,
            _ => TitleKeyword,
        });
    }
    if category == NO_CATEGORY && request.advanced_search? == NO_ADVANCED_SEARCH {
        return Some(match mode {
            NORMAL if request.app_name => TitleAppName,
            NORMAL => TitleHomepage,
            SUBSCRIPTION => TitleSubscription,
            _ => NoTitle,
        });
    }
    Some(if category.count_ones() == 1 {
        TitleCategory
    } else {
        NoTitle
    })
}

/// A search from a list in `mode`.
fn search_applied(mode: i32) -> Vec<GalleryListEffect> {
    use GalleryListEffect::{
        AwaitSearchBarClosed, NewQuery, NewSubscriptionQuery, OpenList, RefreshList, ReplaceQuery,
    };
    let query = if mode == SUBSCRIPTION {
        NewSubscriptionQuery
    } else {
        NewQuery
    };
    if matches!(mode, TOPLIST | WHATS_HOT) {
        vec![query, AwaitSearchBarClosed, OpenList]
    } else {
        vec![query, ReplaceQuery, RefreshList]
    }
}

/// The action buttons of a list in `mode`, in the original's order.
fn fab_shown(mode: i32) -> Vec<GalleryListEffect> {
    use GalleryListEffect::{OfferGoTo, OfferLastPage, OfferRefresh, OfferShuffle};
    let mut effects = Vec::with_capacity(4);
    if matches!(mode, NORMAL | UPLOADER | TAG) {
        effects.push(OfferShuffle);
    }
    effects.push(OfferRefresh);
    if mode != WHATS_HOT {
        effects.extend([OfferGoTo, OfferLastPage]);
    }
    effects
}

#[cfg(test)]
mod tests;
