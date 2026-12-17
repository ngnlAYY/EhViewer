use super::{Action, Category, Effect, plan};

use Action::{
    CategoryPicked, CloudPageLoaded, DateChosen, DeleteConfirmed, DeletePlanned, DeleteTapped,
    DestinationPicked, DownloadTapped, FabShown, GoToTapped, LastPageTapped, ListPulled,
    LocalSourceCreated, MovePlanned, MoveTapped, PagerShown, QueryShown, RefreshTapped,
    SearchApplied, SearchBarToggled, SelectionFabShown, SheetShown, ShuffleTapped,
};
use Effect::{
    ClearSelection, CloseSheet, ConfirmDelete, DownloadSelection, DropRepeatedGalleries, HideFab,
    JumpToOldest, KeepPlaceOnRefresh, ListCategories, ListCloud, ListLocal, LoadAllLocal,
    LoadCategory, LoadLocalMatches, NameCategory, NameCloud, NameLocal, OfferDelete, OfferDownload,
    OfferGoTo, OfferLastPage, OfferMove, OfferRefresh, OfferSelectAll, OfferShuffle,
    OpenRandomLocal, PageCloud, PageLocal, PickDate, PickDestination, PlanDelete, PlanMove,
    RefreshList, RememberCategories, RememberCategory, ResetPosition, RunBatch, SearchCategory,
    SearchLocally, SeekDate, ShowFab, ShowSearchBar, TakeSelection, TitleName, TitleNameKeyword,
};

const LOCAL: Category = Category::Local;
const ALL: Category = Category::All;

const fn shown(category: Category, keyed: bool) -> Action {
    QueryShown { category, keyed }
}

#[test]
fn a_category_is_a_number_the_site_gives() {
    assert_eq!(Category::from_id(-2), Some(LOCAL));
    assert_eq!(Category::from_id(-1), Some(ALL));
    for id in 0..=9 {
        let category = Category::from_id(id).expect("a cloud category");
        assert_eq!(
            category,
            Category::Cloud(u8::try_from(id).expect("a digit"))
        );
        assert_eq!(category.id(), id);
    }
    assert_eq!(LOCAL.id(), -2);
    assert_eq!(ALL.id(), -1);
    for id in [-3, 10, i32::MIN, i32::MAX] {
        assert_eq!(Category::from_id(id), None, "{id}");
    }
}

#[test]
fn the_list_is_named_after_its_category() {
    assert_eq!(plan(shown(ALL, false)), vec![NameCloud, TitleName]);
    for category in 0..=9 {
        assert_eq!(
            plan(shown(Category::Cloud(category), false)),
            vec![NameCategory, TitleName]
        );
    }
    assert_eq!(
        plan(shown(Category::Cloud(2), true)),
        vec![NameCategory, TitleNameKeyword]
    );
}

#[test]
fn the_local_favourites_are_searched_here_and_keep_their_place() {
    assert_eq!(
        plan(shown(LOCAL, false)),
        vec![
            ShowSearchBar,
            NameLocal,
            TitleName,
            SearchLocally,
            KeepPlaceOnRefresh
        ]
    );
    assert_eq!(
        plan(shown(LOCAL, true)),
        vec![
            ShowSearchBar,
            NameLocal,
            TitleNameKeyword,
            SearchLocally,
            KeepPlaceOnRefresh
        ]
    );
}

#[test]
fn the_sheet_lists_the_cloud_only_when_signed_in() {
    assert_eq!(plan(SheetShown { signed_in: false }), vec![ListLocal]);
    assert_eq!(
        plan(SheetShown { signed_in: true }),
        vec![ListLocal, ListCloud, ListCategories]
    );
}

#[test]
fn a_picked_category_loads_and_is_remembered() {
    assert_eq!(
        plan(CategoryPicked),
        vec![
            LoadCategory,
            RefreshList,
            RememberCategory,
            ShowFab,
            CloseSheet
        ]
    );
    assert_eq!(plan(SearchApplied), vec![SearchCategory, RefreshList]);
}

#[test]
fn the_search_bar_hides_the_action_button_and_clears_the_selection() {
    assert_eq!(
        plan(SearchBarToggled { expanded: true }),
        vec![HideFab, ClearSelection]
    );
    assert_eq!(plan(SearchBarToggled { expanded: false }), vec![ShowFab]);
}

#[test]
fn only_the_local_favourites_shuffle() {
    assert_eq!(
        plan(FabShown { category: LOCAL }),
        vec![OfferShuffle, OfferGoTo, OfferRefresh, OfferLastPage]
    );
    for category in [ALL, Category::Cloud(0), Category::Cloud(9)] {
        assert_eq!(
            plan(FabShown { category }),
            vec![OfferGoTo, OfferRefresh, OfferLastPage]
        );
    }
}

#[test]
fn the_action_buttons_move_the_list() {
    assert_eq!(plan(ShuffleTapped), vec![OpenRandomLocal]);
    assert_eq!(plan(GoToTapped), vec![PickDate]);
    assert_eq!(plan(DateChosen), vec![SeekDate, RefreshList]);
    assert_eq!(plan(RefreshTapped), vec![ResetPosition, RefreshList]);
    assert_eq!(plan(ListPulled), vec![ResetPosition, RefreshList]);
    assert_eq!(plan(LastPageTapped), vec![JumpToOldest, RefreshList]);
}

#[test]
fn a_selection_offers_select_all_download_delete_and_move() {
    assert_eq!(
        plan(SelectionFabShown),
        vec![OfferSelectAll, OfferDownload, OfferDelete, OfferMove]
    );
    assert_eq!(plan(DownloadTapped), vec![TakeSelection, DownloadSelection]);
}

#[test]
fn a_delete_takes_the_selection_before_it_asks() {
    assert_eq!(plan(DeleteTapped), vec![TakeSelection, ConfirmDelete]);
    assert_eq!(plan(DeleteConfirmed), vec![PlanDelete]);
    assert_eq!(
        plan(DeletePlanned { refresh: true }),
        vec![RunBatch, RefreshList]
    );
    assert_eq!(plan(DeletePlanned { refresh: false }), vec![RunBatch]);
}

#[test]
fn a_move_lists_the_cloud_only_when_signed_in_and_runs_unless_it_changes_nothing() {
    assert_eq!(
        plan(MoveTapped { signed_in: false }),
        vec![ListLocal, PickDestination]
    );
    assert_eq!(
        plan(MoveTapped { signed_in: true }),
        vec![ListLocal, ListCategories, PickDestination]
    );
    assert_eq!(plan(DestinationPicked), vec![TakeSelection, PlanMove]);
    assert_eq!(
        plan(MovePlanned { refresh: true }),
        vec![RunBatch, RefreshList]
    );
    assert_eq!(plan(MovePlanned { refresh: false }), Vec::new());
}

#[test]
fn the_local_favourites_page_from_the_device_and_a_cloud_category_by_its_links() {
    assert_eq!(plan(PagerShown { category: LOCAL }), vec![PageLocal]);
    for category in [ALL, Category::Cloud(0), Category::Cloud(9)] {
        assert_eq!(
            plan(PagerShown { category }),
            vec![PageCloud, DropRepeatedGalleries]
        );
    }
    assert_eq!(
        plan(LocalSourceCreated { keyed: false }),
        vec![LoadAllLocal]
    );
    assert_eq!(
        plan(LocalSourceCreated { keyed: true }),
        vec![LoadLocalMatches]
    );
    assert_eq!(plan(CloudPageLoaded), vec![RememberCategories]);
}
