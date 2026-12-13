//! The favourites' query: the original `FavoritesScreen.kt`.
//!
//! The list is named after its category: a cloud category by the name the
//! site gave it, the local favourites, or all cloud favourites; a keyword
//! joins the name in the title. The local favourites are searched on the
//! device and keep their place when they reload, and showing them brings
//! the search bar back. The category sheet lists the local favourites and,
//! when signed in, all cloud favourites and the ten cloud categories.
//!
//! A category picked in the sheet loads, is remembered, the action button
//! shows again and the sheet closes. A search loads the category with its
//! keyword. Opening the search bar hides the action button and clears the
//! selection; closing it shows the button. The action buttons: shuffle on
//! the local favourites, then go to, refresh and last page. Shuffle opens a
//! random local favourite; go to asks for a date and loads from it; refresh
//! and a pulled list load from the start; last page loads the oldest
//! favourites.
//!
//! Nothing is kept between steps: each request carries the facts its step
//! reads. The names, the query, the favourites and the list stay on
//! Android.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "favoritesScreen";
/// The largest request accepted, in CBOR bytes: a request is a few flags
/// and a category.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid favourites request";
/// `FavListUrlBuilder.FAV_CAT_LOCAL`: the local favourites.
const LOCAL: i32 = -2;
/// `FavListUrlBuilder.FAV_CAT_ALL`: every cloud favourite.
const ALL: i32 = -1;
/// The site's ten cloud categories.
const CLOUD_CATEGORIES: RangeInclusive<i32> = 0..=9;

/// What happened on the favourites, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FavoritesAction {
    /// The list shows a query: its `category`, and whether it has a keyword
    /// (`keyed`).
    QueryShown,
    /// The category sheet is built; `signedIn` says whether the user is.
    SheetShown,
    /// A category was picked in the sheet.
    CategoryPicked,
    /// A search was applied.
    SearchApplied,
    /// The search bar opened or closed (`expanded`).
    SearchBarToggled,
    /// The action buttons are built for a list in `category`.
    FabShown,
    /// The shuffle button.
    ShuffleTapped,
    /// The go-to button.
    GoToTapped,
    /// A date was picked.
    DateChosen,
    /// The refresh button.
    RefreshTapped,
    /// The list was pulled down at its start.
    ListPulled,
    /// The last-page button.
    LastPageTapped,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoritesRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: FavoritesAction,
    /// `queryShown`, `fabShown`: the list's category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<i32>,
    /// `queryShown`: whether the query has a keyword that is not blank.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keyed: bool,
    /// `sheetShown`: whether the user is signed in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_in: bool,
    /// `searchBarToggled`: whether the search bar opened.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expanded: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FavoritesEffect {
    /// Bring the search bar back into view.
    ShowSearchBar,
    /// Name the list "Local favorites".
    NameLocal,
    /// Name the list "Cloud favorites".
    NameCloud,
    /// Name the list after its cloud category.
    NameCategory,
    /// Title: the name.
    TitleName,
    /// Title: the name and the keyword.
    TitleNameKeyword,
    /// Search the favourites on the device.
    SearchLocally,
    /// Keep the list's place when it reloads.
    KeepPlaceOnRefresh,
    /// Sheet row: the local favourites.
    ListLocal,
    /// Sheet row: every cloud favourite.
    ListCloud,
    /// Sheet rows: the ten cloud categories.
    ListCategories,
    /// Load the picked category in place of the list's query.
    LoadCategory,
    /// Reload the list.
    RefreshList,
    /// Remember the picked category.
    RememberCategory,
    /// Show the action button again.
    ShowFab,
    /// Hide the action button.
    HideFab,
    /// Close the side sheet.
    CloseSheet,
    /// Load the list's category with the search's keyword.
    SearchCategory,
    /// Clear the selection.
    ClearSelection,
    /// Offer the shuffle button.
    OfferShuffle,
    /// Offer the go-to button.
    OfferGoTo,
    /// Offer the refresh button.
    OfferRefresh,
    /// Offer the last-page button.
    OfferLastPage,
    /// Open a random local favourite, when there is one.
    OpenRandomLocal,
    /// Ask for a date; report `dateChosen` once one is picked.
    PickDate,
    /// Load the list from the picked date.
    SeekDate,
    /// Load the list from the start.
    ResetPosition,
    /// Load the list's oldest favourites.
    JumpToOldest,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoritesPlan {
    /// What Android runs, in order.
    pub effects: Vec<FavoritesEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &FavoritesRequest) -> ApiEnvelope<FavoritesPlan> {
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
fn carries_only_its_facts(request: &FavoritesRequest) -> bool {
    use FavoritesAction::{FabShown, QueryShown, SearchBarToggled, SheetShown};
    let action = request.action;
    let category_read = matches!(action, QueryShown | FabShown);
    request.category.map_or(!category_read, |category| {
        category_read
            && (category == LOCAL || category == ALL || CLOUD_CATEGORIES.contains(&category))
    }) && (action == QueryShown || !request.keyed)
        && (action == SheetShown || !request.signed_in)
        && (action == SearchBarToggled || !request.expanded)
}

fn plan(request: &FavoritesRequest) -> Option<FavoritesPlan> {
    use FavoritesAction as Action;
    use FavoritesEffect::{
        ClearSelection, CloseSheet, HideFab, JumpToOldest, ListCategories, ListCloud, ListLocal,
        LoadCategory, OpenRandomLocal, PickDate, RefreshList, RememberCategory, ResetPosition,
        SearchCategory, SeekDate, ShowFab,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::QueryShown => query_shown(request.category?, request.keyed),
        Action::SheetShown if request.signed_in => vec![ListLocal, ListCloud, ListCategories],
        Action::SheetShown => vec![ListLocal],
        Action::CategoryPicked => {
            vec![
                LoadCategory,
                RefreshList,
                RememberCategory,
                ShowFab,
                CloseSheet,
            ]
        }
        Action::SearchApplied => vec![SearchCategory, RefreshList],
        Action::SearchBarToggled if request.expanded => vec![HideFab, ClearSelection],
        Action::SearchBarToggled => vec![ShowFab],
        Action::FabShown => fab_shown(request.category?),
        Action::ShuffleTapped => vec![OpenRandomLocal],
        Action::GoToTapped => vec![PickDate],
        Action::DateChosen => vec![SeekDate, RefreshList],
        Action::RefreshTapped | Action::ListPulled => vec![ResetPosition, RefreshList],
        Action::LastPageTapped => vec![JumpToOldest, RefreshList],
    };
    Some(FavoritesPlan { effects })
}

/// How a list in `category` shows its query, `keyed` or not.
fn query_shown(category: i32, keyed: bool) -> Vec<FavoritesEffect> {
    use FavoritesEffect::{
        KeepPlaceOnRefresh, NameCategory, NameCloud, NameLocal, SearchLocally, ShowSearchBar,
        TitleName, TitleNameKeyword,
    };
    let title = if keyed { TitleNameKeyword } else { TitleName };
    match category {
        LOCAL => vec![
            ShowSearchBar,
            NameLocal,
            title,
            SearchLocally,
            KeepPlaceOnRefresh,
        ],
        ALL => vec![NameCloud, title],
        _ => vec![NameCategory, title],
    }
}

/// The action buttons of a list in `category`, in the original's order.
fn fab_shown(category: i32) -> Vec<FavoritesEffect> {
    use FavoritesEffect::{OfferGoTo, OfferLastPage, OfferRefresh, OfferShuffle};
    let mut effects = Vec::with_capacity(4);
    if category == LOCAL {
        effects.push(OfferShuffle);
    }
    effects.extend([OfferGoTo, OfferRefresh, OfferLastPage]);
    effects
}

#[cfg(test)]
mod tests;
