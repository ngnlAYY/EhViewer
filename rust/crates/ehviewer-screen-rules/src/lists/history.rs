//! The history screen's state.
//!
//! The screen keeps the applied search keyword. Applying a search keeps its
//! keyword and refreshes the list, which pages the history's matches for a
//! keyword and the whole history without one; an empty list says there is no
//! history, or with a keyword that nothing matched. The search bar's clear
//! button asks first and then clears the history, and a gallery swiped away
//! leaves the history.
//!
//! The caller owns the [`State`], which is `Clone` so it can be saved with
//! the screen's instance state; a recreated screen keeps its keyword. The
//! list, the swiped gallery and the dialog stay with the caller.

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The search bar applied a keyword, which may be empty.
    SearchApplied(String),
    /// The search bar's clear button.
    ClearTapped,
    /// The user confirmed clearing the history.
    ClearConfirmed,
    /// A gallery was swiped away.
    GalleryDismissed,
}

/// What an empty list says.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EmptyHint {
    /// No gallery was viewed yet.
    NoHistory,
    /// Nothing matched the keyword.
    NoMatch,
}

/// What the screen renders.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The keyword the list searches the history for; `None` when it pages
    /// the whole history.
    pub search: Option<String>,
    /// What the list says when it is empty.
    pub empty_hint: EmptyHint,
}

/// An effect the caller runs, in order. Each acts on what the action named.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Reload the list from the view's search.
    RefreshList,
    /// Ask whether to clear the history; report `ClearConfirmed` if so.
    ConfirmClear,
    /// Clear the history.
    ClearHistory,
    /// Delete the swiped gallery from the history.
    DeleteGallery,
}

/// The screen's state: the applied keyword, empty for the whole history.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct State {
    keyword: String,
}

impl State {
    /// A new screen paging the whole history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one action and returns the effects to run, in order.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::SearchApplied(keyword) => {
                // The list refreshes after every search, the same keyword
                // included.
                self.keyword = keyword;
                vec![Effect::RefreshList]
            }
            Action::ClearTapped => vec![Effect::ConfirmClear],
            Action::ClearConfirmed => vec![Effect::ClearHistory],
            Action::GalleryDismissed => vec![Effect::DeleteGallery],
        }
    }

    /// What the screen renders. Any keyword that is not empty is searched
    /// for, blanks too.
    #[must_use]
    pub fn view(&self) -> View {
        if self.keyword.is_empty() {
            View {
                search: None,
                empty_hint: EmptyHint::NoHistory,
            }
        } else {
            View {
                search: Some(self.keyword.clone()),
                empty_hint: EmptyHint::NoMatch,
            }
        }
    }
}

#[cfg(test)]
mod tests;
