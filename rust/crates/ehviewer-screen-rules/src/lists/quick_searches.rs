//! The gallery list's quick search sheet.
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
//! Nothing is kept between steps: each action carries the facts its step
//! reads, and the quick searches, their names and the list stay with the
//! caller. Which query is a duplicate and which name is taken are
//! `ehviewer_domain::quick_search`'s, and the order `ehviewer_domain::library`'s.

use std::fmt;

use ehviewer_domain::quick_search::creation_allowed;

/// The list modes the app knows, from the home list to the
/// toplists.
const LIST_MODES: std::ops::RangeInclusive<i32> = 0..=6;
/// What's hot, the list a quick search opens as another list.
const WHATS_HOT: i32 = 3;

/// The outcome of checking the name dialog's input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameCheck {
    /// The name is empty.
    Empty,
    /// A saved quick search has the name.
    Taken,
    /// The name is usable.
    Free,
}

/// What happened on the sheet, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The sheet was shown.
    SheetShown,
    /// The sheet's help button.
    ReadmeTapped,
    /// The sheet's add button, with the list's mode.
    AddTapped {
        /// The list's mode.
        mode: i32,
    },
    /// The list's query was checked against the saved ones.
    DuplicateChecked {
        /// Whether a saved quick search has the same query and progress.
        duplicate: bool,
    },
    /// The name dialog's input was checked.
    NameChecked(NameCheck),
    /// A quick search was swiped away.
    DeleteSwiped,
    /// The delete confirmation closed.
    DeleteAnswered {
        /// Whether the delete was confirmed.
        confirmed: bool,
    },
    /// A quick search was tapped, with the list's mode.
    QuickSearchTapped {
        /// The list's mode.
        mode: i32,
    },
    /// A drag ended.
    DragStopped {
        /// Whether the drag changed the order.
        changed: bool,
    },
}

/// A list mode outside the ones the app knows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnknownMode(pub i32);

impl fmt::Display for UnknownMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown list mode {}", self.0)
    }
}

impl std::error::Error for UnknownMode {}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Load the saved quick searches into the sheet.
    LoadQuickSearches,
    /// Say what a quick search keeps.
    ShowReadme,
    /// Say an image search cannot be a quick search.
    ShowImageSearchRefused,
    /// Check the list's query and progress against the saved quick
    /// searches; report [`Action::DuplicateChecked`].
    CheckDuplicate,
    /// Name the duplicate.
    ShowDuplicate,
    /// Ask for a name; report [`Action::NameChecked`] for each input confirmed.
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
    /// [`Action::DeleteAnswered`].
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

/// The effects to run for one action, in order.
///
/// # Errors
///
/// [`UnknownMode`] when an action carries a list mode outside `0..=6`.
pub fn update(action: Action) -> Result<Vec<Effect>, UnknownMode> {
    use Effect::{
        AppendQuickSearch, AskName, CheckDuplicate, CloseSheet, ConfirmDelete, DeleteQuickSearch,
        InsertQuickSearch, LoadQuickSearches, OpenList, RefreshList, RejectEmptyName,
        RejectTakenName, RememberSaveProgress, RemoveQuickSearch, RenumberQuickSearches,
        ReplaceList, ResetSwipe, SaveOrder, ShowDuplicate, ShowFab, ShowImageSearchRefused,
        ShowReadme,
    };
    if let Action::AddTapped { mode } | Action::QuickSearchTapped { mode } = action
        && !LIST_MODES.contains(&mode)
    {
        return Err(UnknownMode(mode));
    }
    Ok(match action {
        Action::SheetShown => vec![LoadQuickSearches],
        Action::ReadmeTapped => vec![ShowReadme],
        Action::AddTapped { mode } if creation_allowed(mode) => vec![CheckDuplicate],
        Action::AddTapped { .. } => vec![ShowImageSearchRefused],
        Action::DuplicateChecked { duplicate: true } => vec![ShowDuplicate],
        Action::DuplicateChecked { duplicate: false } => vec![AskName],
        Action::NameChecked(NameCheck::Empty) => vec![RejectEmptyName],
        Action::NameChecked(NameCheck::Taken) => vec![RejectTakenName],
        // The quick search is added to the database first, for its id, and
        // only then to the sheet.
        Action::NameChecked(NameCheck::Free) => {
            vec![InsertQuickSearch, AppendQuickSearch, RememberSaveProgress]
        }
        Action::DeleteSwiped => vec![ConfirmDelete],
        Action::DeleteAnswered { confirmed: true } => {
            vec![DeleteQuickSearch, RenumberQuickSearches, RemoveQuickSearch]
        }
        Action::DeleteAnswered { confirmed: false } => vec![ResetSwipe],
        Action::QuickSearchTapped { mode: WHATS_HOT } => vec![OpenList, CloseSheet],
        Action::QuickSearchTapped { .. } => vec![ReplaceList, RefreshList, ShowFab, CloseSheet],
        Action::DragStopped { changed: true } => vec![SaveOrder],
        Action::DragStopped { changed: false } => vec![],
    })
}

#[cfg(test)]
mod tests;
