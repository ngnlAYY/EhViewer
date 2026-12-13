//! A list's selection: the original `FavoritesScreen.kt` and
//! `DownloadsScreen.kt`, which select their galleries the same way.
//!
//! A long press selects an item. While any item is selected, a tap selects
//! or deselects the item tapped; otherwise it opens the item. Select all
//! selects every item the list has loaded. The main action button opens or
//! closes its menu and clears the selection. While items are selected the
//! action button shows with its menu open, a tap elsewhere does not close
//! it, the menu offers what acts on the selection in place of the list's own
//! actions, and the drawer cannot be swiped open.
//!
//! Nothing is kept between steps: each request carries whether any item is
//! selected and whether the tapped one is. The items and the selection stay
//! on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "listSelection";
/// The largest request accepted, in CBOR bytes: a request is a few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid list selection request";

/// What happened on the list.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SelectionAction {
    /// An item was tapped: `selecting` says whether any item is selected
    /// and `checked` whether this one is.
    ItemTapped,
    /// An item was long-pressed.
    ItemLongPressed,
    /// The select-all button.
    SelectAllTapped,
    /// The main action button opened or closed its menu (`expanded`).
    MenuToggled,
    /// The list shows, with items `selecting` or not.
    SelectionShown,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: SelectionAction,
    /// `itemTapped`, `selectionShown`: whether any item is selected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub selecting: bool,
    /// `itemTapped` while selecting: whether the tapped item is selected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// `menuToggled`: whether the menu opened.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expanded: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SelectionEffect {
    /// Select the item.
    CheckItem,
    /// Deselect the item.
    UncheckItem,
    /// Open the item.
    OpenItem,
    /// Select every item the list has loaded.
    CheckLoaded,
    /// Keep the menu open.
    OpenMenu,
    /// Keep the menu closed.
    CloseMenu,
    /// Clear the selection.
    ClearSelection,
    /// Show the action button with its menu open, and keep it open on a tap
    /// elsewhere.
    PinMenu,
    /// The menu offers what acts on the selection.
    OfferSelectionActions,
    /// The menu offers the list's own actions.
    OfferListActions,
    /// The drawer cannot be swiped open.
    LockDrawer,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionPlan {
    /// What Android runs, in order.
    pub effects: Vec<SelectionEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &SelectionRequest) -> ApiEnvelope<SelectionPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// Whether `request` carries only the facts its action reads; an item is
/// only selected while the list is selecting.
fn carries_only_its_facts(request: &SelectionRequest) -> bool {
    use SelectionAction::{ItemTapped, MenuToggled, SelectionShown};
    let action = request.action;
    (matches!(action, ItemTapped | SelectionShown) || !request.selecting)
        && (action == ItemTapped && request.selecting || !request.checked)
        && (action == MenuToggled || !request.expanded)
}

fn plan(request: &SelectionRequest) -> Option<SelectionPlan> {
    use SelectionAction as Action;
    use SelectionEffect::{
        CheckItem, CheckLoaded, ClearSelection, CloseMenu, LockDrawer, OfferListActions,
        OfferSelectionActions, OpenItem, OpenMenu, PinMenu, UncheckItem,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::ItemTapped if !request.selecting => vec![OpenItem],
        Action::ItemTapped if request.checked => vec![UncheckItem],
        Action::ItemTapped | Action::ItemLongPressed => vec![CheckItem],
        Action::SelectAllTapped => vec![CheckLoaded],
        Action::MenuToggled if request.expanded => vec![OpenMenu, ClearSelection],
        Action::MenuToggled => vec![CloseMenu, ClearSelection],
        Action::SelectionShown if request.selecting => {
            vec![PinMenu, OfferSelectionActions, LockDrawer]
        }
        Action::SelectionShown => vec![OfferListActions],
    };
    Some(SelectionPlan { effects })
}

#[cfg(test)]
mod tests;
