use super::{SelectionAction, SelectionEffect, SelectionPlan, SelectionRequest, build_envelope};
use crate::contracts::RustError;
use std::fmt::Write as _;

use SelectionAction::{ItemLongPressed, ItemTapped, MenuToggled, SelectAllTapped, SelectionShown};
use SelectionEffect::{
    CheckItem, CheckLoaded, ClearSelection, CloseMenu, LockDrawer, OfferListActions,
    OfferSelectionActions, OpenItem, OpenMenu, PinMenu, UncheckItem,
};

const fn request(action: SelectionAction) -> SelectionRequest {
    SelectionRequest {
        version: 1,
        action,
        selecting: false,
        checked: false,
        expanded: false,
    }
}

const fn selecting(action: SelectionAction) -> SelectionRequest {
    SelectionRequest {
        selecting: true,
        ..request(action)
    }
}

const fn checked() -> SelectionRequest {
    SelectionRequest {
        checked: true,
        ..selecting(ItemTapped)
    }
}

const fn opened() -> SelectionRequest {
    SelectionRequest {
        expanded: true,
        ..request(MenuToggled)
    }
}

fn effects(request: &SelectionRequest) -> Vec<SelectionEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "listSelection")
    );
    let SelectionPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &SelectionRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid list selection request".to_owned(),
            ))
}

#[test]
fn a_tap_opens_an_item_unless_the_list_is_selecting() {
    assert_eq!(effects(&request(ItemTapped)), vec![OpenItem]);
    assert_eq!(effects(&selecting(ItemTapped)), vec![CheckItem]);
    assert_eq!(effects(&checked()), vec![UncheckItem]);
}

#[test]
fn a_long_press_selects_and_select_all_takes_the_loaded_items() {
    assert_eq!(effects(&request(ItemLongPressed)), vec![CheckItem]);
    assert_eq!(effects(&request(SelectAllTapped)), vec![CheckLoaded]);
}

#[test]
fn the_main_action_button_clears_the_selection() {
    assert_eq!(effects(&opened()), vec![OpenMenu, ClearSelection]);
    assert_eq!(
        effects(&request(MenuToggled)),
        vec![CloseMenu, ClearSelection]
    );
}

#[test]
fn a_selection_pins_the_menu_and_locks_the_drawer() {
    assert_eq!(
        effects(&selecting(SelectionShown)),
        vec![PinMenu, OfferSelectionActions, LockDrawer]
    );
    assert_eq!(effects(&request(SelectionShown)), vec![OfferListActions]);
}

#[test]
fn a_request_carries_only_the_facts_its_step_reads() {
    assert!(rejected(&SelectionRequest {
        version: 2,
        ..request(ItemTapped)
    }));
    // An item is only selected while the list is selecting.
    assert!(rejected(&SelectionRequest {
        checked: true,
        ..request(ItemTapped)
    }));
    assert!(rejected(&SelectionRequest {
        checked: true,
        ..selecting(SelectionShown)
    }));
    assert!(rejected(&selecting(ItemLongPressed)));
    assert!(rejected(&selecting(SelectAllTapped)));
    assert!(rejected(&selecting(MenuToggled)));
    assert!(rejected(&SelectionRequest {
        expanded: true,
        ..request(SelectionShown)
    }));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin selection and bridge tests send.
fn wire_cases() -> Vec<(&'static str, SelectionRequest)> {
    vec![
        ("tapped", request(ItemTapped)),
        ("tappedSelecting", selecting(ItemTapped)),
        ("tappedChecked", checked()),
        ("longPressed", request(ItemLongPressed)),
        ("selectAll", request(SelectAllTapped)),
        ("menuOpened", opened()),
        ("menuClosed", request(MenuToggled)),
        ("shownSelecting", selecting(SelectionShown)),
        ("shown", request(SelectionShown)),
        (
            "badVersion",
            SelectionRequest {
                version: 2,
                ..request(ItemTapped)
            },
        ),
        (
            "badChecked",
            SelectionRequest {
                checked: true,
                ..request(ItemTapped)
            },
        ),
        ("badFact", selecting(ItemLongPressed)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<SelectionRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/list_selection_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
