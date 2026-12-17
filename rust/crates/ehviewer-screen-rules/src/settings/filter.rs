//! The filter screen's state, which lists the stored filters by mode and
//! adds, switches and deletes them.
//!
//! Once the store's filters load they are grouped by mode, in the modes'
//! order, and a tip shows while every group is empty. The add dialog keeps an
//! error: a blank text says so; otherwise the dialog stores the filter, then
//! closes and appends it to its mode, or says the store already holds that
//! text for that mode. A row's checkbox flips the filter and stores it; its
//! delete button asks first, then deletes it.
//!
//! The state keeps the filters, the dialog's error and the add in flight, and
//! decides each step. The caller runs the store (`EhFilter`), shows the
//! dialogs and reports what happened; the help dialog, which keeps nothing,
//! stays with the caller. An action that arrives when the screen does not
//! expect it changes nothing.
//!
//! A second submission while a filter is being stored is ignored, so a
//! dialog cannot resume twice; a failed store leaves the dialog open for
//! another submission. A filter stored before the list loaded joins
//! the list when it loads.

use std::collections::HashSet;
use std::fmt;

/// What a filter matches, in the order the screen groups them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// A gallery's title.
    Title,
    /// A gallery's uploader.
    Uploader,
    /// A gallery's tag.
    Tag,
    /// A gallery's tag namespace.
    TagNamespace,
    /// A comment's poster.
    Commenter,
    /// A comment's text.
    Comment,
}

/// The modes in the order the screen shows them.
const MODES: [Mode; 6] = [
    Mode::Title,
    Mode::Uploader,
    Mode::Tag,
    Mode::TagNamespace,
    Mode::Commenter,
    Mode::Comment,
];

/// A filter the store holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredFilter {
    /// The store's id.
    pub id: i64,
    /// What it matches.
    pub mode: Mode,
    /// The text it matches.
    pub text: String,
    /// Whether it applies.
    pub enable: bool,
}

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The screen launched.
    Launched,
    /// The store's filters loaded, in the store's order.
    FiltersLoaded(Vec<StoredFilter>),
    /// The add button was tapped.
    AddTapped,
    /// The add dialog's button was tapped.
    AddSubmitted {
        /// The chosen mode.
        mode: Mode,
        /// The typed text.
        text: String,
        /// Whether the text is blank, as the platform's string rules say.
        blank: bool,
    },
    /// The add dialog went without being closed.
    AddDismissed,
    /// Storing the submitted filter ended.
    FilterRemembered {
        /// The id when the store added it, none when it already held that
        /// text for that mode.
        id: Option<i64>,
    },
    /// A row or its checkbox was tapped.
    ToggleTapped {
        /// The filter's id.
        id: i64,
    },
    /// Storing the submitted filter failed; the dialog stays open for another
    /// submission.
    AddFailed,
    /// The filter was flipped and stored.
    FilterTriggered {
        /// The filter's id.
        id: i64,
        /// Whether the filter applies now.
        enable: bool,
    },
    /// A row's delete button was tapped.
    DeleteTapped {
        /// The filter's id.
        id: i64,
    },
    /// The deletion was confirmed.
    DeleteConfirmed {
        /// The filter's id.
        id: i64,
    },
    /// The filter was deleted from the store.
    FilterForgotten {
        /// The filter's id.
        id: i64,
    },
}

/// Why the add dialog refused a text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddError {
    /// The text is blank.
    Empty,
    /// The store already holds the text for that mode.
    Exists,
}

/// A row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownFilter {
    /// The store's id, which keys the row.
    pub id: i64,
    /// The text it matches.
    pub text: String,
    /// Whether its checkbox is checked.
    pub enable: bool,
}

/// A mode's header and rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    /// The mode, which titles and keys the header.
    pub mode: Mode,
    /// Its filters, in the store's order.
    pub filters: Vec<ShownFilter>,
}

/// What the screen renders.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The filters loaded, so the list shows.
    pub loaded: bool,
    /// The modes that hold a filter, in their order.
    pub groups: Vec<Group>,
    /// The list loaded empty, so it shows the tip.
    pub show_tip: bool,
    /// The add dialog's error.
    pub add_error: Option<AddError>,
}

/// An effect the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Read the store's filters; report `FiltersLoaded`.
    LoadFilters,
    /// Show the add dialog; report `AddDismissed` when it goes without
    /// `CloseAddDialog`.
    OpenAddDialog,
    /// Store the filter the action submitted; report `FilterRemembered`.
    RememberFilter,
    /// Close the add dialog.
    CloseAddDialog,
    /// Flip the filter the action named and store it; report
    /// `FilterTriggered`.
    TriggerFilter,
    /// Ask whether to delete the filter the action named; report
    /// `DeleteConfirmed` once confirmed.
    ConfirmDelete,
    /// Delete the filter the action named from the store; report
    /// `FilterForgotten`.
    ForgetFilter,
}

/// The store reported something it cannot have.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Two loaded filters share an id.
    DuplicateId(i64),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId(id) => write!(f, "the store listed filter {id} twice"),
        }
    }
}

impl std::error::Error for Error {}

/// Where the list is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    /// The screen has not launched.
    New,
    /// The store's filters are loading.
    Loading,
    /// The list shows.
    Loaded,
}

/// The open add dialog.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct AddDialog {
    error: Option<AddError>,
    /// This dialog submitted the add in flight, so its end closes it.
    submitted: bool,
}

/// A filter being stored.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Draft {
    mode: Mode,
    text: String,
}

/// The screen's state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct State {
    phase: Phase,
    /// The store's filters: once loaded, the list; before, those this screen
    /// stored.
    filters: Vec<StoredFilter>,
    dialog: Option<AddDialog>,
    adding: Option<Draft>,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// A new screen, not yet launched.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: Phase::New,
            filters: Vec::new(),
            dialog: None,
            adding: None,
        }
    }

    fn position(&self, id: i64) -> Option<usize> {
        self.filters.iter().position(|filter| filter.id == id)
    }

    /// Applies one action and returns the effects to run, in order.
    ///
    /// # Errors
    ///
    /// Fails, leaving the state as it was, when the loaded filters repeat an
    /// id.
    pub fn update(&mut self, action: Action) -> Result<Vec<Effect>, Error> {
        let mut effects = Vec::new();
        match action {
            Action::Launched if self.phase == Phase::New => {
                self.phase = Phase::Loading;
                effects.push(Effect::LoadFilters);
            }
            Action::FiltersLoaded(loaded) if self.phase == Phase::Loading => {
                self.load(loaded)?;
            }
            Action::AddTapped if self.dialog.is_none() => {
                self.dialog = Some(AddDialog::default());
                effects.push(Effect::OpenAddDialog);
            }
            Action::AddSubmitted { mode, text, blank } if self.adding.is_none() => {
                if let Some(dialog) = self.dialog.as_mut() {
                    if blank {
                        dialog.error = Some(AddError::Empty);
                    } else {
                        *dialog = AddDialog {
                            error: None,
                            submitted: true,
                        };
                        self.adding = Some(Draft { mode, text });
                        effects.push(Effect::RememberFilter);
                    }
                }
            }
            Action::AddDismissed => self.dialog = None,
            Action::FilterRemembered { id } => self.remembered(id, &mut effects),
            Action::AddFailed => {
                if self.adding.take().is_some()
                    && let Some(dialog) = self.dialog.as_mut()
                {
                    dialog.submitted = false;
                }
            }
            Action::ToggleTapped { id }
                if self.phase == Phase::Loaded && self.position(id).is_some() =>
            {
                effects.push(Effect::TriggerFilter);
            }
            Action::FilterTriggered { id, enable } => {
                if let Some(index) = self.position(id) {
                    self.filters[index].enable = enable;
                }
            }
            Action::DeleteTapped { id }
                if self.phase == Phase::Loaded && self.position(id).is_some() =>
            {
                effects.push(Effect::ConfirmDelete);
            }
            Action::DeleteConfirmed { id } if self.position(id).is_some() => {
                effects.push(Effect::ForgetFilter);
            }
            Action::FilterForgotten { id } => {
                if let Some(index) = self.position(id) {
                    self.filters.remove(index);
                }
            }
            _ => {}
        }
        Ok(effects)
    }

    fn load(&mut self, mut filters: Vec<StoredFilter>) -> Result<(), Error> {
        let mut seen = HashSet::with_capacity(filters.len());
        if let Some(repeated) = filters.iter().find(|filter| !seen.insert(filter.id)) {
            return Err(Error::DuplicateId(repeated.id));
        }
        // A filter this screen stored before the list loaded may be missing
        // from it.
        for early in self.filters.drain(..) {
            if !filters.iter().any(|filter| filter.id == early.id) {
                filters.push(early);
            }
        }
        self.filters = filters;
        self.phase = Phase::Loaded;
        Ok(())
    }

    fn remembered(&mut self, id: Option<i64>, effects: &mut Vec<Effect>) {
        let Some(draft) = self.adding.take() else {
            return;
        };
        let submitted = self.dialog.is_some_and(|dialog| dialog.submitted);
        match id {
            Some(id) => {
                if self.position(id).is_none() {
                    self.filters.push(StoredFilter {
                        id,
                        mode: draft.mode,
                        text: draft.text,
                        enable: true,
                    });
                }
                if submitted {
                    self.dialog = None;
                    effects.push(Effect::CloseAddDialog);
                }
            }
            None if submitted => {
                self.dialog = Some(AddDialog {
                    error: Some(AddError::Exists),
                    submitted: false,
                });
            }
            None => {}
        }
    }

    /// What the screen renders.
    #[must_use]
    pub fn view(&self) -> View {
        let loaded = self.phase == Phase::Loaded;
        let groups: Vec<Group> = if loaded {
            MODES
                .iter()
                .filter_map(|&mode| {
                    let filters: Vec<ShownFilter> = self
                        .filters
                        .iter()
                        .filter(|filter| filter.mode == mode)
                        .map(|filter| ShownFilter {
                            id: filter.id,
                            text: filter.text.clone(),
                            enable: filter.enable,
                        })
                        .collect();
                    (!filters.is_empty()).then_some(Group { mode, filters })
                })
                .collect()
        } else {
            Vec::new()
        };
        View {
            loaded,
            show_tip: loaded && groups.is_empty(),
            groups,
            add_error: self.dialog.and_then(|dialog| dialog.error),
        }
    }
}

#[cfg(test)]
mod tests;
