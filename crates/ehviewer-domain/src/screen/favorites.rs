//! The favourites screen's decisions: the list's query, its category sheet,
//! its action buttons, batches on a selection and its paging.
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
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The names, the query, the favourites and the list stay with the
//! caller.

/// A favourites category, as the site numbers it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum Category {
    /// The local favourites.
    Local,
    /// Every cloud favourite.
    All,
    /// One of the site's ten cloud categories, `0..=9`.
    Cloud(u8),
}

impl Category {
    /// The category the number names: `-2` for the local favourites, `-1`
    /// for every cloud favourite and `0..=9` for a cloud category.
    #[must_use]
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            -2 => Some(Self::Local),
            -1 => Some(Self::All),
            0..=9 => u8::try_from(id).ok().map(Self::Cloud),
            _ => None,
        }
    }

    /// The category's number.
    #[must_use]
    pub fn id(self) -> i32 {
        match self {
            Self::Local => -2,
            Self::All => -1,
            Self::Cloud(index) => i32::from(index),
        }
    }
}

/// What happened on the favourites, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The list shows a query.
    QueryShown {
        /// The list's category.
        category: Category,
        /// Whether the query has a keyword.
        keyed: bool,
    },
    /// The category sheet is built.
    SheetShown {
        /// Whether the user is signed in.
        signed_in: bool,
    },
    /// A category was picked in the sheet.
    CategoryPicked,
    /// A search was applied.
    SearchApplied,
    /// The search bar opened or closed.
    SearchBarToggled {
        /// Whether the search bar opened.
        expanded: bool,
    },
    /// The action buttons are built for a list in `category`.
    FabShown {
        /// The list's category.
        category: Category,
    },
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
    /// The delete's batch was planned.
    DeletePlanned {
        /// Whether the batch reloads the list.
        refresh: bool,
    },
    /// The move button.
    MoveTapped {
        /// Whether the user is signed in.
        signed_in: bool,
    },
    /// A destination was picked.
    DestinationPicked,
    /// The move's batch was planned.
    MovePlanned {
        /// Whether the batch reloads the list, which it does unless it
        /// changes nothing.
        refresh: bool,
    },
    /// The list's pages are set up for `category`.
    PagerShown {
        /// The list's category.
        category: Category,
    },
    /// The local favourites' pages load again.
    LocalSourceCreated {
        /// Whether the query has a keyword that is not blank.
        keyed: bool,
    },
    /// A cloud page loaded.
    CloudPageLoaded,
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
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
    /// Ask for a date; report `DateChosen` once one is picked.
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
    /// Ask to delete the taken galleries; report `DeleteConfirmed` once
    /// confirmed.
    ConfirmDelete,
    /// Plan the delete's batch for the list's category; report
    /// `DeletePlanned`.
    PlanDelete,
    /// Ask which of the listed rows to move to; report `DestinationPicked`.
    PickDestination,
    /// Plan the move's batch from the list's category to the picked one;
    /// report `MovePlanned`.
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

/// The effects the caller runs for one action, in order.
#[must_use]
pub fn plan(action: Action) -> Vec<Effect> {
    use Effect::{
        ClearSelection, CloseSheet, ConfirmDelete, DownloadSelection, DropRepeatedGalleries,
        HideFab, JumpToOldest, ListCategories, ListCloud, ListLocal, LoadAllLocal, LoadCategory,
        LoadLocalMatches, OfferDelete, OfferDownload, OfferMove, OfferSelectAll, OpenRandomLocal,
        PageCloud, PageLocal, PickDate, PickDestination, PlanDelete, PlanMove, RefreshList,
        RememberCategories, RememberCategory, ResetPosition, RunBatch, SearchCategory, SeekDate,
        ShowFab, TakeSelection,
    };
    match action {
        Action::QueryShown { category, keyed } => query_shown(category, keyed),
        Action::SheetShown { signed_in: true } => vec![ListLocal, ListCloud, ListCategories],
        Action::SheetShown { signed_in: false } => vec![ListLocal],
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
        Action::SearchBarToggled { expanded: true } => vec![HideFab, ClearSelection],
        Action::SearchBarToggled { expanded: false } => vec![ShowFab],
        Action::FabShown { category } => fab_shown(category),
        Action::ShuffleTapped => vec![OpenRandomLocal],
        Action::GoToTapped => vec![PickDate],
        Action::DateChosen => vec![SeekDate, RefreshList],
        Action::RefreshTapped | Action::ListPulled => vec![ResetPosition, RefreshList],
        Action::LastPageTapped => vec![JumpToOldest, RefreshList],
        Action::SelectionFabShown => vec![OfferSelectAll, OfferDownload, OfferDelete, OfferMove],
        Action::DownloadTapped => vec![TakeSelection, DownloadSelection],
        Action::DeleteTapped => vec![TakeSelection, ConfirmDelete],
        Action::DeleteConfirmed => vec![PlanDelete],
        Action::DeletePlanned { refresh: true } | Action::MovePlanned { refresh: true } => {
            vec![RunBatch, RefreshList]
        }
        Action::DeletePlanned { refresh: false } => vec![RunBatch],
        Action::MoveTapped { signed_in: true } => {
            vec![ListLocal, ListCategories, PickDestination]
        }
        Action::MoveTapped { signed_in: false } => vec![ListLocal, PickDestination],
        Action::DestinationPicked => vec![TakeSelection, PlanMove],
        // A move that changes nothing runs nothing.
        Action::MovePlanned { refresh: false } => Vec::new(),
        Action::PagerShown {
            category: Category::Local,
        } => vec![PageLocal],
        Action::PagerShown { .. } => vec![PageCloud, DropRepeatedGalleries],
        Action::LocalSourceCreated { keyed: true } => vec![LoadLocalMatches],
        Action::LocalSourceCreated { keyed: false } => vec![LoadAllLocal],
        Action::CloudPageLoaded => vec![RememberCategories],
    }
}

/// How a list in `category` shows its query, `keyed` or not.
fn query_shown(category: Category, keyed: bool) -> Vec<Effect> {
    use Effect::{
        KeepPlaceOnRefresh, NameCategory, NameCloud, NameLocal, SearchLocally, ShowSearchBar,
        TitleName, TitleNameKeyword,
    };
    let title = if keyed { TitleNameKeyword } else { TitleName };
    match category {
        Category::Local => vec![
            ShowSearchBar,
            NameLocal,
            title,
            SearchLocally,
            KeepPlaceOnRefresh,
        ],
        Category::All => vec![NameCloud, title],
        Category::Cloud(_) => vec![NameCategory, title],
    }
}

/// The action buttons of a list in `category`, in order.
fn fab_shown(category: Category) -> Vec<Effect> {
    use Effect::{OfferGoTo, OfferLastPage, OfferRefresh, OfferShuffle};
    let mut effects = Vec::with_capacity(4);
    if category == Category::Local {
        effects.push(OfferShuffle);
    }
    effects.extend([OfferGoTo, OfferRefresh, OfferLastPage]);
    effects
}

#[cfg(test)]
mod tests;
