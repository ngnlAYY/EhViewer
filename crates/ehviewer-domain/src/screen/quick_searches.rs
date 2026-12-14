//! The gallery list's quick search sheet: the original `GalleryListScreen.kt`.
//!
//! Showing the sheet loads the saved quick searches; its help button says
//! what a quick search keeps. Adding one is refused for an image search.
//! Otherwise the list's query and where it resumes are checked against the
//! saved ones first, and a duplicate is named instead of added. The name
//! dialog rejects an empty name and a name in use, and keeps the dialog
//! open; an accepted name is added to the database, then to the sheet, and
//! the dialog's save-progress choice is remembered.
//!
//! A quick search swiped away is deleted after a confirmation: from the
//! database, then the rest are renumbered and it leaves the sheet; a
//! cancelled confirmation puts the row back. Tapping one opens it: What's
//! hot opens it as another list, any other list loads it in place, shows
//! the floating button again and reloads; the sheet closes either way. A
//! drag that changed the order saves the rows it moved.
//!
//! Nothing is kept between steps: each request carries the facts its step
//! reads, and the quick searches, their names and the list stay on Android.
//! Which query is a duplicate and which name is taken were already
//! `ehviewer_domain::quick_search`'s, and the order `ehviewer_domain::library`'s.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};
use crate::quick_search::creation_allowed;

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "quickSearches";
/// The largest request accepted, in CBOR bytes: a version, an action, a
/// list mode and a few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid quick searches request";
/// The list modes `ListUrlBuilder` knows, from the home list to the
/// toplists.
const LIST_MODES: std::ops::RangeInclusive<i32> = 0..=6;
/// What's hot, the list a quick search opens as another list.
const WHATS_HOT: i32 = 3;

/// What happened on the sheet, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QuickSearchesAction {
    /// The sheet was shown.
    SheetShown,
    /// The sheet's help button.
    ReadmeTapped,
    /// The sheet's add button, with the list's `mode`.
    AddTapped,
    /// The list's query was checked against the saved ones, with whether
    /// one is a `duplicate`.
    DuplicateChecked,
    /// The name dialog's input was checked: `empty`, or `taken` by a
    /// saved quick search, or neither.
    NameChecked,
    /// A quick search was swiped away.
    DeleteSwiped,
    /// The delete confirmation closed, with `confirmed`.
    DeleteAnswered,
    /// A quick search was tapped, with the list's `mode`.
    QuickSearchTapped,
    /// A drag ended, with whether it `changed` the order.
    DragStopped,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct QuickSearchesRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: QuickSearchesAction,
    /// `addTapped`, `quickSearchTapped`: the list's mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<i32>,
    /// `duplicateChecked`: whether a saved quick search has the same query
    /// and progress.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub duplicate: bool,
    /// `nameChecked`: whether the name is empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty: bool,
    /// `nameChecked`: whether a saved quick search has the name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub taken: bool,
    /// `deleteAnswered`: whether the delete was confirmed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirmed: bool,
    /// `dragStopped`: whether the drag changed the order.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QuickSearchesEffect {
    /// Load the saved quick searches into the sheet.
    LoadQuickSearches,
    /// Say what a quick search keeps.
    ShowReadme,
    /// Say an image search cannot be a quick search.
    ShowImageSearchRefused,
    /// Check the list's query and progress against the saved quick
    /// searches; report `duplicateChecked`.
    CheckDuplicate,
    /// Name the duplicate.
    ShowDuplicate,
    /// Ask for a name; report `nameChecked` for each input confirmed.
    AskName,
    /// Keep the dialog open and say the name is empty.
    RejectEmptyName,
    /// Keep the dialog open and say the name is in use.
    RejectTakenName,
    /// Add the named quick search to the database.
    InsertQuickSearch,
    /// Add it to the sheet.
    AppendQuickSearch,
    /// Remember the dialog's save-progress choice.
    RememberSaveProgress,
    /// Ask whether to delete the swiped quick search; report
    /// `deleteAnswered`.
    ConfirmDelete,
    /// Delete it from the database.
    DeleteQuickSearch,
    /// Renumber the quick searches after it.
    RenumberQuickSearches,
    /// Remove it from the sheet.
    RemoveQuickSearch,
    /// Put the swiped row back.
    ResetSwipe,
    /// Open the tapped quick search as another list.
    OpenList,
    /// Load the tapped quick search in place of the list's query.
    ReplaceList,
    /// Reload the list.
    RefreshList,
    /// Show the floating button again.
    ShowFab,
    /// Close the sheet.
    CloseSheet,
    /// Save the rows the drag moved.
    SaveOrder,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickSearchesPlan {
    /// What Android runs, in order.
    pub effects: Vec<QuickSearchesEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &QuickSearchesRequest) -> ApiEnvelope<QuickSearchesPlan> {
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
fn carries_only_its_facts(request: &QuickSearchesRequest) -> bool {
    use QuickSearchesAction::{
        AddTapped, DeleteAnswered, DragStopped, DuplicateChecked, NameChecked, QuickSearchTapped,
    };
    let action = request.action;
    let mode_read = matches!(action, AddTapped | QuickSearchTapped);
    request
        .mode
        .map_or(!mode_read, |mode| mode_read && LIST_MODES.contains(&mode))
        && (matches!(action, DuplicateChecked) || !request.duplicate)
        && (matches!(action, NameChecked) || !(request.empty || request.taken))
        && !(request.empty && request.taken)
        && (matches!(action, DeleteAnswered) || !request.confirmed)
        && (matches!(action, DragStopped) || !request.changed)
}

fn plan(request: &QuickSearchesRequest) -> Option<QuickSearchesPlan> {
    use QuickSearchesAction as Action;
    use QuickSearchesEffect::{
        AppendQuickSearch, AskName, CheckDuplicate, CloseSheet, ConfirmDelete, DeleteQuickSearch,
        InsertQuickSearch, LoadQuickSearches, OpenList, RefreshList, RejectEmptyName,
        RejectTakenName, RememberSaveProgress, RemoveQuickSearch, RenumberQuickSearches,
        ReplaceList, ResetSwipe, SaveOrder, ShowDuplicate, ShowFab, ShowImageSearchRefused,
        ShowReadme,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::SheetShown => vec![LoadQuickSearches],
        Action::ReadmeTapped => vec![ShowReadme],
        Action::AddTapped if creation_allowed(request.mode?) => vec![CheckDuplicate],
        Action::AddTapped => vec![ShowImageSearchRefused],
        Action::DuplicateChecked if request.duplicate => vec![ShowDuplicate],
        Action::DuplicateChecked => vec![AskName],
        Action::NameChecked if request.empty => vec![RejectEmptyName],
        Action::NameChecked if request.taken => vec![RejectTakenName],
        // The original added the quick search to the database first, for its
        // id, and only then to the sheet.
        Action::NameChecked => vec![InsertQuickSearch, AppendQuickSearch, RememberSaveProgress],
        Action::DeleteSwiped => vec![ConfirmDelete],
        Action::DeleteAnswered if request.confirmed => {
            vec![DeleteQuickSearch, RenumberQuickSearches, RemoveQuickSearch]
        }
        Action::DeleteAnswered => vec![ResetSwipe],
        Action::QuickSearchTapped if request.mode? == WHATS_HOT => vec![OpenList, CloseSheet],
        Action::QuickSearchTapped => vec![ReplaceList, RefreshList, ShowFab, CloseSheet],
        Action::DragStopped if request.changed => vec![SaveOrder],
        Action::DragStopped => vec![],
    };
    Some(QuickSearchesPlan { effects })
}

#[cfg(test)]
mod tests;
