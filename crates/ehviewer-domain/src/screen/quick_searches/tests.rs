use super::{
    QuickSearchesAction, QuickSearchesEffect, QuickSearchesPlan, QuickSearchesRequest,
    build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use QuickSearchesAction::{
    AddTapped, DeleteAnswered, DeleteSwiped, DragStopped, DuplicateChecked, NameChecked,
    QuickSearchTapped, ReadmeTapped, SheetShown,
};
use QuickSearchesEffect::{
    AppendQuickSearch, AskName, CheckDuplicate, CloseSheet, ConfirmDelete, DeleteQuickSearch,
    InsertQuickSearch, LoadQuickSearches, OpenList, RefreshList, RejectEmptyName, RejectTakenName,
    RememberSaveProgress, RemoveQuickSearch, RenumberQuickSearches, ReplaceList, ResetSwipe,
    SaveOrder, ShowDuplicate, ShowFab, ShowImageSearchRefused, ShowReadme,
};

const HOME: i32 = 0;
const WHATS_HOT: i32 = 3;
const IMAGE_SEARCH: i32 = 4;
const TOPLIST: i32 = 6;

const fn request(action: QuickSearchesAction) -> QuickSearchesRequest {
    QuickSearchesRequest {
        version: 1,
        action,
        mode: None,
        duplicate: false,
        empty: false,
        taken: false,
        confirmed: false,
        changed: false,
    }
}

const fn in_mode(action: QuickSearchesAction, mode: i32) -> QuickSearchesRequest {
    QuickSearchesRequest {
        mode: Some(mode),
        ..request(action)
    }
}

const fn named(empty: bool, taken: bool) -> QuickSearchesRequest {
    QuickSearchesRequest {
        empty,
        taken,
        ..request(NameChecked)
    }
}

fn effects(request: &QuickSearchesRequest) -> Vec<QuickSearchesEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "quickSearches")
    );
    let QuickSearchesPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &QuickSearchesRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid quick searches request".to_owned(),
            ))
}

#[test]
fn the_sheet_loads_the_quick_searches_and_explains_them() {
    assert_eq!(effects(&request(SheetShown)), vec![LoadQuickSearches]);
    assert_eq!(effects(&request(ReadmeTapped)), vec![ShowReadme]);
}

#[test]
fn an_add_checks_for_a_duplicate_except_for_an_image_search() {
    for mode in [HOME, WHATS_HOT, TOPLIST] {
        assert_eq!(effects(&in_mode(AddTapped, mode)), vec![CheckDuplicate]);
    }
    assert_eq!(
        effects(&in_mode(AddTapped, IMAGE_SEARCH)),
        vec![ShowImageSearchRefused]
    );
    let duplicate = QuickSearchesRequest {
        duplicate: true,
        ..request(DuplicateChecked)
    };
    assert_eq!(effects(&duplicate), vec![ShowDuplicate]);
    assert_eq!(effects(&request(DuplicateChecked)), vec![AskName]);
}

#[test]
fn a_name_is_added_to_the_database_before_the_sheet() {
    assert_eq!(effects(&named(true, false)), vec![RejectEmptyName]);
    assert_eq!(effects(&named(false, true)), vec![RejectTakenName]);
    assert_eq!(
        effects(&named(false, false)),
        vec![InsertQuickSearch, AppendQuickSearch, RememberSaveProgress]
    );
}

#[test]
fn a_delete_is_confirmed_first_and_a_cancel_puts_the_row_back() {
    assert_eq!(effects(&request(DeleteSwiped)), vec![ConfirmDelete]);
    let confirmed = QuickSearchesRequest {
        confirmed: true,
        ..request(DeleteAnswered)
    };
    assert_eq!(
        effects(&confirmed),
        vec![DeleteQuickSearch, RenumberQuickSearches, RemoveQuickSearch]
    );
    assert_eq!(effects(&request(DeleteAnswered)), vec![ResetSwipe]);
}

#[test]
fn whats_hot_opens_a_quick_search_as_another_list() {
    assert_eq!(
        effects(&in_mode(QuickSearchTapped, WHATS_HOT)),
        vec![OpenList, CloseSheet]
    );
    for mode in [HOME, IMAGE_SEARCH, TOPLIST] {
        assert_eq!(
            effects(&in_mode(QuickSearchTapped, mode)),
            vec![ReplaceList, RefreshList, ShowFab, CloseSheet]
        );
    }
}

#[test]
fn only_a_drag_that_moved_rows_saves_them() {
    let changed = QuickSearchesRequest {
        changed: true,
        ..request(DragStopped)
    };
    assert_eq!(effects(&changed), vec![SaveOrder]);
    assert_eq!(effects(&request(DragStopped)), vec![]);
}

#[test]
fn requests_with_facts_their_action_does_not_read_are_rejected() {
    assert!(rejected(&QuickSearchesRequest {
        version: 2,
        ..request(SheetShown)
    }));
    assert!(rejected(&request(AddTapped)));
    assert!(rejected(&request(QuickSearchTapped)));
    assert!(rejected(&in_mode(SheetShown, HOME)));
    assert!(rejected(&in_mode(AddTapped, -1)));
    assert!(rejected(&in_mode(AddTapped, 7)));
    assert!(rejected(&named(true, true)));
    for action in [
        SheetShown,
        ReadmeTapped,
        DuplicateChecked,
        DeleteSwiped,
        DeleteAnswered,
        DragStopped,
    ] {
        assert!(rejected(&QuickSearchesRequest {
            empty: true,
            ..request(action)
        }));
        assert!(rejected(&QuickSearchesRequest {
            taken: true,
            ..request(action)
        }));
    }
    for (action, flag) in [
        (SheetShown, "duplicate"),
        (NameChecked, "confirmed"),
        (DeleteAnswered, "changed"),
    ] {
        let mut wrong = request(action);
        match flag {
            "duplicate" => wrong.duplicate = true,
            "confirmed" => wrong.confirmed = true,
            _ => wrong.changed = true,
        }
        assert!(rejected(&wrong), "{action:?} with {flag}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, QuickSearchesRequest)> {
    vec![
        ("sheetShown", request(SheetShown)),
        ("readmeTapped", request(ReadmeTapped)),
        ("addTapped", in_mode(AddTapped, HOME)),
        ("addTappedImageSearch", in_mode(AddTapped, IMAGE_SEARCH)),
        (
            "duplicate",
            QuickSearchesRequest {
                duplicate: true,
                ..request(DuplicateChecked)
            },
        ),
        ("noDuplicate", request(DuplicateChecked)),
        ("nameEmpty", named(true, false)),
        ("nameTaken", named(false, true)),
        ("nameAccepted", named(false, false)),
        ("deleteSwiped", request(DeleteSwiped)),
        (
            "deleteConfirmed",
            QuickSearchesRequest {
                confirmed: true,
                ..request(DeleteAnswered)
            },
        ),
        ("deleteCancelled", request(DeleteAnswered)),
        ("tapped", in_mode(QuickSearchTapped, HOME)),
        ("tappedWhatsHot", in_mode(QuickSearchTapped, WHATS_HOT)),
        (
            "dragChanged",
            QuickSearchesRequest {
                changed: true,
                ..request(DragStopped)
            },
        ),
        ("dragUnchanged", request(DragStopped)),
        (
            "badVersion",
            QuickSearchesRequest {
                version: 2,
                ..request(SheetShown)
            },
        ),
        ("badMode", in_mode(AddTapped, 7)),
        ("badFlag", in_mode(SheetShown, HOME)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<QuickSearchesRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/quick_searches_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
