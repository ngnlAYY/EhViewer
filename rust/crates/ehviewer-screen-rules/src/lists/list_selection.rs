//! A list's selection, shared by the favourites and the downloads, which
//! select their galleries the same way.
//!
//! A long press selects an item. While any item is selected, a tap selects
//! or deselects the item tapped; otherwise it opens the item. Select all
//! selects every item the list has loaded. The main action button opens or
//! closes its menu and clears the selection. While items are selected the
//! action button shows with its menu open, a tap elsewhere does not close
//! it, the menu offers what acts on the selection in place of the list's own
//! actions, and the drawer cannot be swiped open.
//!
//! Nothing is kept between steps: each action carries whether any item is
//! selected and whether the tapped one is. The items and the selection stay
//! with the caller.

/// What a tap found on the list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tap {
    /// No item is selected.
    NotSelecting,
    /// Items are selected; `checked` says whether the tapped one is.
    Selecting {
        /// Whether the tapped item is selected.
        checked: bool,
    },
}

/// What happened on the list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// An item was tapped.
    ItemTapped(Tap),
    /// An item was long-pressed.
    ItemLongPressed,
    /// The select-all button.
    SelectAllTapped,
    /// The main action button opened or closed its menu.
    MenuToggled {
        /// Whether the menu opened.
        expanded: bool,
    },
    /// The list shows.
    SelectionShown {
        /// Whether any item is selected.
        selecting: bool,
    },
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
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

/// The effects the caller runs for one action.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        CheckItem, CheckLoaded, ClearSelection, CloseMenu, LockDrawer, OfferListActions,
        OfferSelectionActions, OpenItem, OpenMenu, PinMenu, UncheckItem,
    };
    match action {
        Action::ItemTapped(Tap::NotSelecting) => vec![OpenItem],
        Action::ItemTapped(Tap::Selecting { checked: true }) => vec![UncheckItem],
        Action::ItemTapped(Tap::Selecting { checked: false }) | Action::ItemLongPressed => {
            vec![CheckItem]
        }
        Action::SelectAllTapped => vec![CheckLoaded],
        Action::MenuToggled { expanded: true } => vec![OpenMenu, ClearSelection],
        Action::MenuToggled { expanded: false } => vec![CloseMenu, ClearSelection],
        Action::SelectionShown { selecting: true } => {
            vec![PinMenu, OfferSelectionActions, LockDrawer]
        }
        Action::SelectionShown { selecting: false } => vec![OfferListActions],
    }
}

#[cfg(test)]
mod tests;
