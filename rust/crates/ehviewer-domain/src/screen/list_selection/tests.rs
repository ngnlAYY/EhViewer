use super::{Action, Effect, Tap, plan};

use Action::{ItemLongPressed, ItemTapped, MenuToggled, SelectAllTapped, SelectionShown};
use Effect::{
    CheckItem, CheckLoaded, ClearSelection, CloseMenu, LockDrawer, OfferListActions,
    OfferSelectionActions, OpenItem, OpenMenu, PinMenu, UncheckItem,
};

#[test]
fn a_tap_opens_an_item_unless_the_list_is_selecting() {
    assert_eq!(plan(ItemTapped(Tap::NotSelecting)), vec![OpenItem]);
    assert_eq!(
        plan(ItemTapped(Tap::Selecting { checked: false })),
        vec![CheckItem]
    );
    assert_eq!(
        plan(ItemTapped(Tap::Selecting { checked: true })),
        vec![UncheckItem]
    );
}

#[test]
fn a_long_press_selects_and_select_all_takes_the_loaded_items() {
    assert_eq!(plan(ItemLongPressed), vec![CheckItem]);
    assert_eq!(plan(SelectAllTapped), vec![CheckLoaded]);
}

#[test]
fn the_main_action_button_clears_the_selection() {
    assert_eq!(
        plan(MenuToggled { expanded: true }),
        vec![OpenMenu, ClearSelection]
    );
    assert_eq!(
        plan(MenuToggled { expanded: false }),
        vec![CloseMenu, ClearSelection]
    );
}

#[test]
fn a_selection_pins_the_menu_and_locks_the_drawer() {
    assert_eq!(
        plan(SelectionShown { selecting: true }),
        vec![PinMenu, OfferSelectionActions, LockDrawer]
    );
    assert_eq!(
        plan(SelectionShown { selecting: false }),
        vec![OfferListActions]
    );
}
