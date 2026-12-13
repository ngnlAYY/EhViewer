//! The filter screen's state: the original `FilterScreen.kt`, which lists the
//! stored filters by mode and adds, switches and deletes them.
//!
//! The original grouped the store's filters by mode in `remember` once they
//! loaded, in the modes' order, and showed a tip while every group was empty.
//! Its add dialog kept an error: a blank text said so; otherwise the dialog
//! stored the filter, then closed and appended it to its mode, or said the
//! store already held that text for that mode. A row's checkbox flipped the filter and
//! stored it; its delete button asked first, then deleted it.
//!
//! Rust keeps the filters, the dialog's error and the add in flight, and
//! decides each step. Android runs the store (`EhFilter`), shows the dialogs
//! and reports what happened; the help dialog, which keeps nothing, stays in
//! Compose. The state stays in `remember`, as the original's did. An action
//! that arrives when the screen does not expect it changes nothing.
//!
//! Two cases the original did not survive: a second submission while a
//! filter is being stored, after which it could resume its dialog twice, is
//! ignored; a filter stored before the list loaded, which it appended to a
//! list not yet there, joins the list when it loads.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "filterScreen";
/// The largest request accepted, in CBOR bytes: about this much text of
/// filters, which the state carries.
pub const MAX_REQUEST_BYTES: usize = 4 * 1024 * 1024;
const INVALID_REQUEST: &str = "Invalid filter screen request";
const INVALID_STATE: &str = "Invalid filter screen state";

/// What a filter matches, in the order the screen groups them.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterMode {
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
const MODES: [FilterMode; 6] = [
    FilterMode::Title,
    FilterMode::Uploader,
    FilterMode::Tag,
    FilterMode::TagNamespace,
    FilterMode::Commenter,
    FilterMode::Comment,
];

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterScreenAction {
    /// A new screen; the only action without a state.
    Start,
    /// The screen's `LaunchedEffect` started.
    Launched,
    /// The store's filters loaded: needs `filters`, in the store's order.
    FiltersLoaded,
    /// The add button was tapped.
    AddTapped,
    /// The add dialog's button was tapped: needs `mode`, `text` and
    /// whether the text is blank.
    AddSubmitted,
    /// The add dialog went without being closed.
    AddDismissed,
    /// Storing the submitted filter ended: `id` when the store added it,
    /// none when it already held that text for that mode.
    FilterRemembered,
    /// A row or its checkbox was tapped: needs `id`.
    ToggleTapped,
    /// The filter was flipped and stored: needs `id` and its `enable`.
    FilterTriggered,
    /// A row's delete button was tapped: needs `id`.
    DeleteTapped,
    /// The deletion was confirmed: needs `id`.
    DeleteConfirmed,
    /// The filter was deleted from the store: needs `id`.
    FilterForgotten,
}

/// A filter the store holds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredFilter {
    /// The store's id.
    pub id: i64,
    /// What it matches.
    pub mode: FilterMode,
    /// The text it matches.
    pub text: String,
    /// Whether it applies.
    pub enable: bool,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: FilterScreenAction,
    /// `filtersLoaded`: the store's filters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<StoredFilter>,
    /// `addSubmitted`: the chosen mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<FilterMode>,
    /// `addSubmitted`: the typed text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// `addSubmitted`: the text is blank, as Kotlin's `isBlank` says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text_blank: bool,
    /// The filter the action names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// `filterTriggered`: whether the filter applies now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enable: bool,
}

/// Why the add dialog refused a text.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AddError {
    /// The text is blank.
    Empty,
    /// The store already holds the text for that mode.
    Exists,
}

/// A row.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFilter {
    /// The store's id, which keys the row.
    pub id: i64,
    /// The text it matches.
    pub text: String,
    /// Whether its checkbox is checked.
    pub enable: bool,
}

/// A mode's header and rows.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterGroup {
    /// The mode, which titles and keys the header.
    pub mode: FilterMode,
    /// Its filters, in the store's order.
    pub filters: Vec<ShownFilter>,
}

/// What Compose renders.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterScreenView {
    /// The filters loaded, so the list shows.
    pub loaded: bool,
    /// The modes that hold a filter, in their order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<FilterGroup>,
    /// The list loaded empty, so it shows the tip.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_tip: bool,
    /// The add dialog's error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_error: Option<AddError>,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterScreenEffect {
    /// Read the store's filters; report `filtersLoaded`.
    LoadFilters,
    /// Show the add dialog; report `addDismissed` when it goes without
    /// `closeAddDialog`.
    OpenAddDialog,
    /// Store the filter the request submitted; report `filterRemembered`.
    RememberFilter,
    /// Close the add dialog.
    CloseAddDialog,
    /// Flip the filter the request named and store it; report
    /// `filterTriggered`.
    TriggerFilter,
    /// Ask whether to delete the filter the request named; report
    /// `deleteConfirmed` once confirmed.
    ConfirmDelete,
    /// Delete the filter the request named from the store; report
    /// `filterForgotten`.
    ForgetFilter,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: FilterScreenView,
    /// What Android runs, in order.
    pub effects: Vec<FilterScreenEffect>,
}

/// Where the list is.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    /// The `LaunchedEffect` has not started.
    New,
    /// The store's filters are loading.
    Loading,
    /// The list shows.
    Loaded,
}

/// The open add dialog.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct AddDialog {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<AddError>,
    /// This dialog submitted the add in flight, so its end closes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    submitted: bool,
}

/// A filter being stored.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    mode: FilterMode,
    text: String,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct FilterState {
    phase: Phase,
    /// The store's filters: once loaded, the list; before, those this screen
    /// stored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    filters: Vec<StoredFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dialog: Option<AddDialog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    adding: Option<Draft>,
}

impl FilterState {
    fn position(&self, id: Option<i64>) -> Option<usize> {
        self.filters.iter().position(|filter| Some(filter.id) == id)
    }

    fn is_valid(&self) -> bool {
        let submitted = self.dialog.as_ref().is_some_and(|dialog| dialog.submitted);
        unique_ids(&self.filters)
            && (!submitted || self.adding.is_some())
            && !self
                .dialog
                .as_ref()
                .is_some_and(|dialog| dialog.submitted && dialog.error.is_some())
    }
}

fn unique_ids(filters: &[StoredFilter]) -> bool {
    let mut seen = HashSet::with_capacity(filters.len());
    filters.iter().all(|filter| seen.insert(filter.id))
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &FilterScreenRequest) -> ApiEnvelope<FilterScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

fn plan(request: &FilterScreenRequest) -> Result<FilterScreenPlan, &'static str> {
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (FilterScreenAction::Start, None) => FilterState {
            phase: Phase::New,
            filters: Vec::new(),
            dialog: None,
            adding: None,
        },
        (FilterScreenAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => serde_cbor::from_slice::<FilterState>(bytes)
            .ok()
            .filter(FilterState::is_valid)
            .ok_or(INVALID_STATE)?,
    };
    let effects = reduce(&mut state, request)?;
    Ok(FilterScreenPlan {
        state: ByteBuf::from(serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?),
        view: view(&state),
        effects,
    })
}

fn reduce(
    state: &mut FilterState,
    request: &FilterScreenRequest,
) -> Result<Vec<FilterScreenEffect>, &'static str> {
    use FilterScreenAction as Action;
    use FilterScreenEffect as Effect;
    let loaded = state.phase == Phase::Loaded;
    let found = state.position(request.id);
    let mut effects = Vec::new();
    match request.action {
        Action::Launched if state.phase == Phase::New => {
            state.phase = Phase::Loading;
            effects.push(Effect::LoadFilters);
        }
        Action::FiltersLoaded if state.phase == Phase::Loading => {
            if !unique_ids(&request.filters) {
                return Err(INVALID_REQUEST);
            }
            let mut filters = request.filters.clone();
            // A filter this screen stored before the list loaded may be
            // missing from it.
            for early in state.filters.drain(..) {
                if !filters.iter().any(|filter| filter.id == early.id) {
                    filters.push(early);
                }
            }
            state.filters = filters;
            state.phase = Phase::Loaded;
        }
        Action::AddTapped if state.dialog.is_none() => {
            state.dialog = Some(AddDialog::default());
            effects.push(Effect::OpenAddDialog);
        }
        Action::AddSubmitted if state.adding.is_none() => {
            if let Some(dialog) = state.dialog.as_mut() {
                if request.text_blank {
                    dialog.error = Some(AddError::Empty);
                } else {
                    *dialog = AddDialog {
                        error: None,
                        submitted: true,
                    };
                    state.adding = Some(Draft {
                        mode: request.mode.ok_or(INVALID_REQUEST)?,
                        text: request.text.clone().ok_or(INVALID_REQUEST)?,
                    });
                    effects.push(Effect::RememberFilter);
                }
            }
        }
        Action::AddDismissed => state.dialog = None,
        Action::FilterRemembered => {
            if let Some(draft) = state.adding.take() {
                let submitted = state.dialog.as_ref().is_some_and(|dialog| dialog.submitted);
                match request.id {
                    Some(id) => {
                        if found.is_none() {
                            state.filters.push(StoredFilter {
                                id,
                                mode: draft.mode,
                                text: draft.text,
                                enable: true,
                            });
                        }
                        if submitted {
                            state.dialog = None;
                            effects.push(Effect::CloseAddDialog);
                        }
                    }
                    None if submitted => {
                        state.dialog = Some(AddDialog {
                            error: Some(AddError::Exists),
                            submitted: false,
                        });
                    }
                    None => {}
                }
            }
        }
        Action::ToggleTapped if loaded && found.is_some() => effects.push(Effect::TriggerFilter),
        Action::FilterTriggered => {
            if let Some(index) = found {
                state.filters[index].enable = request.enable;
            }
        }
        Action::DeleteTapped if loaded && found.is_some() => effects.push(Effect::ConfirmDelete),
        Action::DeleteConfirmed if found.is_some() => effects.push(Effect::ForgetFilter),
        Action::FilterForgotten => {
            if let Some(index) = found {
                state.filters.remove(index);
            }
        }
        _ => {}
    }
    Ok(effects)
}

fn view(state: &FilterState) -> FilterScreenView {
    let loaded = state.phase == Phase::Loaded;
    let groups: Vec<FilterGroup> = if loaded {
        MODES
            .iter()
            .filter_map(|&mode| {
                let filters: Vec<ShownFilter> = state
                    .filters
                    .iter()
                    .filter(|filter| filter.mode == mode)
                    .map(|filter| ShownFilter {
                        id: filter.id,
                        text: filter.text.clone(),
                        enable: filter.enable,
                    })
                    .collect();
                (!filters.is_empty()).then_some(FilterGroup { mode, filters })
            })
            .collect()
    } else {
        Vec::new()
    };
    FilterScreenView {
        loaded,
        show_tip: loaded && groups.is_empty(),
        groups,
        add_error: state.dialog.as_ref().and_then(|dialog| dialog.error),
    }
}

/// Whether the request carries only the fields its action reads.
fn carries_only_its_fields(request: &FilterScreenRequest) -> bool {
    use FilterScreenAction as Action;
    let submitted = request.action == Action::AddSubmitted;
    let names = matches!(
        request.action,
        Action::ToggleTapped
            | Action::FilterTriggered
            | Action::DeleteTapped
            | Action::DeleteConfirmed
            | Action::FilterForgotten
    );
    (request.action == Action::FiltersLoaded || request.filters.is_empty())
        && submitted == request.mode.is_some()
        && submitted == request.text.is_some()
        && (submitted || !request.text_blank)
        && (request.action == Action::FilterRemembered || names == request.id.is_some())
        && (request.action == Action::FilterTriggered || !request.enable)
}

#[cfg(test)]
mod tests;
