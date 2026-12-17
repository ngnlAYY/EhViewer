use super::{Action, Effect, NameCheck, UnknownMode, update};

use Action::{
    AddTapped, DeleteAnswered, DeleteSwiped, DragStopped, DuplicateChecked, NameChecked,
    QuickSearchTapped, ReadmeTapped, SheetShown,
};
use Effect::{
    AppendQuickSearch, AskName, CheckDuplicate, CloseSheet, ConfirmDelete, DeleteQuickSearch,
    InsertQuickSearch, LoadQuickSearches, OpenList, RefreshList, RejectEmptyName, RejectTakenName,
    RememberSaveProgress, RemoveQuickSearch, RenumberQuickSearches, ReplaceList, ResetSwipe,
    SaveOrder, ShowDuplicate, ShowFab, ShowImageSearchRefused, ShowReadme,
};

const HOME: i32 = 0;
const WHATS_HOT: i32 = 3;
const IMAGE_SEARCH: i32 = 4;
const TOPLIST: i32 = 6;

fn effects(action: Action) -> Vec<Effect> {
    update(action).expect("a known list mode")
}

#[test]
fn the_sheet_loads_the_quick_searches_and_explains_them() {
    assert_eq!(effects(SheetShown), vec![LoadQuickSearches]);
    assert_eq!(effects(ReadmeTapped), vec![ShowReadme]);
}

#[test]
fn an_add_checks_for_a_duplicate_except_for_an_image_search() {
    for mode in [HOME, WHATS_HOT, TOPLIST] {
        assert_eq!(effects(AddTapped { mode }), vec![CheckDuplicate]);
    }
    assert_eq!(
        effects(AddTapped { mode: IMAGE_SEARCH }),
        vec![ShowImageSearchRefused]
    );
    assert_eq!(
        effects(DuplicateChecked { duplicate: true }),
        vec![ShowDuplicate]
    );
    assert_eq!(
        effects(DuplicateChecked { duplicate: false }),
        vec![AskName]
    );
}

#[test]
fn a_name_is_added_to_the_database_before_the_sheet() {
    assert_eq!(
        effects(NameChecked(NameCheck::Empty)),
        vec![RejectEmptyName]
    );
    assert_eq!(
        effects(NameChecked(NameCheck::Taken)),
        vec![RejectTakenName]
    );
    assert_eq!(
        effects(NameChecked(NameCheck::Free)),
        vec![InsertQuickSearch, AppendQuickSearch, RememberSaveProgress]
    );
}

#[test]
fn a_delete_is_confirmed_first_and_a_cancel_puts_the_row_back() {
    assert_eq!(effects(DeleteSwiped), vec![ConfirmDelete]);
    assert_eq!(
        effects(DeleteAnswered { confirmed: true }),
        vec![DeleteQuickSearch, RenumberQuickSearches, RemoveQuickSearch]
    );
    assert_eq!(
        effects(DeleteAnswered { confirmed: false }),
        vec![ResetSwipe]
    );
}

#[test]
fn whats_hot_opens_a_quick_search_as_another_list() {
    assert_eq!(
        effects(QuickSearchTapped { mode: WHATS_HOT }),
        vec![OpenList, CloseSheet]
    );
    for mode in [HOME, IMAGE_SEARCH, TOPLIST] {
        assert_eq!(
            effects(QuickSearchTapped { mode }),
            vec![ReplaceList, RefreshList, ShowFab, CloseSheet]
        );
    }
}

#[test]
fn only_a_drag_that_moved_rows_saves_them() {
    assert_eq!(effects(DragStopped { changed: true }), vec![SaveOrder]);
    assert_eq!(effects(DragStopped { changed: false }), vec![]);
}

#[test]
fn a_list_mode_outside_the_known_ones_is_refused() {
    for mode in [-1, 7] {
        assert_eq!(update(AddTapped { mode }), Err(UnknownMode(mode)));
        assert_eq!(update(QuickSearchTapped { mode }), Err(UnknownMode(mode)));
    }
    assert_eq!(UnknownMode(7).to_string(), "unknown list mode 7");
}
