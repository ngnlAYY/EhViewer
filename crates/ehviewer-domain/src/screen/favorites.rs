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
//! While galleries are selected (`screen::list_selection`) the action
//! buttons are select all, download, delete and move. Download takes the
//! selection and downloads it. Delete takes the selection before it asks to
//! confirm, so a cancelled delete leaves nothing selected; once confirmed the
//! batch for the list's category is planned (`ehviewer_domain::favorite_batch`)
//! and runs, and the list reloads when the plan says so. Move asks where to:
//! the local favourites and, when signed in, the ten cloud categories; a
//! dismissed dialog keeps the selection. Then it takes the selection, plans
//! the batch from the list's category to the picked one and, unless the
//! batch changes nothing, runs it and reloads the list.
//!
//! The local favourites page twenty at a time from the device: all of them,
//! or those matching a keyword that is not blank. A cloud category pages by
//! the site's links (`screen::list_paging`) and drops a gallery an earlier
//! page listed, as the site lists one twice when the favourites move while
//! they are paged; each page it loads remembers the categories' names and
//! counts.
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
    /// The action buttons are built while galleries are selected.
    SelectionFabShown,
    /// The download button.
    DownloadTapped,
    /// The delete button.
    DeleteTapped,
    /// The delete was confirmed.
    DeleteConfirmed,
    /// The delete's batch was planned; `refresh` says whether it reloads
    /// the list.
    DeletePlanned,
    /// The move button; `signedIn` says whether the user is.
    MoveTapped,
    /// A destination was picked.
    DestinationPicked,
    /// The move's batch was planned; `refresh` says whether it reloads the
    /// list, which it does unless it changes nothing.
    MovePlanned,
    /// The list's pages are set up for `category`.
    PagerShown,
    /// The local favourites' pages load again; `keyed` says whether the
    /// query has a keyword that is not blank.
    LocalSourceCreated,
    /// A cloud page loaded.
    CloudPageLoaded,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct FavoritesRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: FavoritesAction,
    /// `queryShown`, `fabShown`, `pagerShown`: the list's category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<i32>,
    /// `queryShown`, `localSourceCreated`: whether the query has a keyword
    /// that is not blank.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keyed: bool,
    /// `sheetShown`, `moveTapped`: whether the user is signed in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_in: bool,
    /// `searchBarToggled`: whether the search bar opened.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expanded: bool,
    /// `deletePlanned`, `movePlanned`: whether the batch reloads the list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refresh: bool,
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
    /// Sheet or move row: the local favourites.
    ListLocal,
    /// Sheet row: every cloud favourite.
    ListCloud,
    /// Sheet or move rows: the ten cloud categories.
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
    /// Offer the select-all button.
    OfferSelectAll,
    /// Offer the download button.
    OfferDownload,
    /// Offer the delete button.
    OfferDelete,
    /// Offer the move button.
    OfferMove,
    /// Take the selected galleries, leaving none selected.
    TakeSelection,
    /// Download the taken galleries.
    DownloadSelection,
    /// Ask to delete the taken galleries; report `deleteConfirmed` once
    /// confirmed.
    ConfirmDelete,
    /// Plan the delete's batch for the list's category; report
    /// `deletePlanned`.
    PlanDelete,
    /// Ask which of the listed rows to move to; report `destinationPicked`.
    PickDestination,
    /// Plan the move's batch from the list's category to the picked one;
    /// report `movePlanned`.
    PlanMove,
    /// Run the planned batch on the taken galleries; a failure shows and
    /// the steps go on.
    RunBatch,
    /// Page the local favourites from the device, twenty at a time.
    PageLocal,
    /// Page the cloud favourites by the site's links.
    PageCloud,
    /// Drop a gallery an earlier page of the same load listed.
    DropRepeatedGalleries,
    /// Load every local favourite.
    LoadAllLocal,
    /// Load the local favourites that match the keyword.
    LoadLocalMatches,
    /// Remember the loaded categories' names and counts, and their total as
    /// the cloud's count.
    RememberCategories,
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
    use FavoritesAction::{
        DeletePlanned, FabShown, LocalSourceCreated, MovePlanned, MoveTapped, PagerShown,
        QueryShown, SearchBarToggled, SheetShown,
    };
    let action = request.action;
    let category_read = matches!(action, QueryShown | FabShown | PagerShown);
    request.category.map_or(!category_read, |category| {
        category_read
            && (category == LOCAL || category == ALL || CLOUD_CATEGORIES.contains(&category))
    }) && (matches!(action, QueryShown | LocalSourceCreated) || !request.keyed)
        && (matches!(action, SheetShown | MoveTapped) || !request.signed_in)
        && (action == SearchBarToggled || !request.expanded)
        && (matches!(action, DeletePlanned | MovePlanned) || !request.refresh)
}

fn plan(request: &FavoritesRequest) -> Option<FavoritesPlan> {
    use FavoritesAction as Action;
    use FavoritesEffect::{
        ClearSelection, CloseSheet, ConfirmDelete, DownloadSelection, DropRepeatedGalleries,
        HideFab, JumpToOldest, ListCategories, ListCloud, ListLocal, LoadAllLocal, LoadCategory,
        LoadLocalMatches, OfferDelete, OfferDownload, OfferMove, OfferSelectAll, OpenRandomLocal,
        PageCloud, PageLocal, PickDate, PickDestination, PlanDelete, PlanMove, RefreshList,
        RememberCategories, RememberCategory, ResetPosition, RunBatch, SearchCategory, SeekDate,
        ShowFab, TakeSelection,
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
        Action::SelectionFabShown => vec![OfferSelectAll, OfferDownload, OfferDelete, OfferMove],
        Action::DownloadTapped => vec![TakeSelection, DownloadSelection],
        Action::DeleteTapped => vec![TakeSelection, ConfirmDelete],
        Action::DeleteConfirmed => vec![PlanDelete],
        Action::DeletePlanned | Action::MovePlanned if request.refresh => {
            vec![RunBatch, RefreshList]
        }
        Action::DeletePlanned => vec![RunBatch],
        Action::MoveTapped if request.signed_in => {
            vec![ListLocal, ListCategories, PickDestination]
        }
        Action::MoveTapped => vec![ListLocal, PickDestination],
        Action::DestinationPicked => vec![TakeSelection, PlanMove],
        // A move that changes nothing runs nothing.
        Action::MovePlanned => Vec::new(),
        Action::PagerShown if request.category? == LOCAL => vec![PageLocal],
        Action::PagerShown => vec![PageCloud, DropRepeatedGalleries],
        Action::LocalSourceCreated if request.keyed => vec![LoadLocalMatches],
        Action::LocalSourceCreated => vec![LoadAllLocal],
        Action::CloudPageLoaded => vec![RememberCategories],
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
