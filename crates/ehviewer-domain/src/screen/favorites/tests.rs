use super::{FavoritesAction, FavoritesEffect, FavoritesPlan, FavoritesRequest, build_envelope};
use crate::contracts::RustError;
use std::fmt::Write as _;

use FavoritesAction::{
    CategoryPicked, CloudPageLoaded, DateChosen, DeleteConfirmed, DeletePlanned, DeleteTapped,
    DestinationPicked, DownloadTapped, FabShown, GoToTapped, LastPageTapped, ListPulled,
    LocalSourceCreated, MovePlanned, MoveTapped, PagerShown, QueryShown, RefreshTapped,
    SearchApplied, SearchBarToggled, SelectionFabShown, SheetShown, ShuffleTapped,
};
use FavoritesEffect::{
    ClearSelection, CloseSheet, ConfirmDelete, DownloadSelection, DropRepeatedGalleries, HideFab,
    JumpToOldest, KeepPlaceOnRefresh, ListCategories, ListCloud, ListLocal, LoadAllLocal,
    LoadCategory, LoadLocalMatches, NameCategory, NameCloud, NameLocal, OfferDelete, OfferDownload,
    OfferGoTo, OfferLastPage, OfferMove, OfferRefresh, OfferSelectAll, OfferShuffle,
    OpenRandomLocal, PageCloud, PageLocal, PickDate, PickDestination, PlanDelete, PlanMove,
    RefreshList, RememberCategories, RememberCategory, ResetPosition, RunBatch, SearchCategory,
    SearchLocally, SeekDate, ShowFab, ShowSearchBar, TakeSelection, TitleName, TitleNameKeyword,
};

const LOCAL: i32 = -2;
const ALL: i32 = -1;

const fn request(action: FavoritesAction) -> FavoritesRequest {
    FavoritesRequest {
        version: 1,
        action,
        category: None,
        keyed: false,
        signed_in: false,
        expanded: false,
        refresh: false,
    }
}

const fn signed_in(action: FavoritesAction) -> FavoritesRequest {
    FavoritesRequest {
        signed_in: true,
        ..request(action)
    }
}

const fn refreshing(action: FavoritesAction) -> FavoritesRequest {
    FavoritesRequest {
        refresh: true,
        ..request(action)
    }
}

const fn in_category(action: FavoritesAction, category: i32) -> FavoritesRequest {
    FavoritesRequest {
        category: Some(category),
        ..request(action)
    }
}

const fn shown(category: i32, keyed: bool) -> FavoritesRequest {
    FavoritesRequest {
        keyed,
        ..in_category(QueryShown, category)
    }
}

fn effects(request: &FavoritesRequest) -> Vec<FavoritesEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "favoritesScreen")
    );
    let FavoritesPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &FavoritesRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid favourites request".to_owned()))
}

#[test]
fn the_list_is_named_after_its_category() {
    assert_eq!(effects(&shown(ALL, false)), vec![NameCloud, TitleName]);
    for category in 0..=9 {
        assert_eq!(
            effects(&shown(category, false)),
            vec![NameCategory, TitleName]
        );
    }
    assert_eq!(
        effects(&shown(2, true)),
        vec![NameCategory, TitleNameKeyword]
    );
}

#[test]
fn the_local_favourites_are_searched_here_and_keep_their_place() {
    assert_eq!(
        effects(&shown(LOCAL, false)),
        vec![
            ShowSearchBar,
            NameLocal,
            TitleName,
            SearchLocally,
            KeepPlaceOnRefresh
        ]
    );
    assert_eq!(
        effects(&shown(LOCAL, true)),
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
    assert_eq!(effects(&request(SheetShown)), vec![ListLocal]);
    assert_eq!(
        effects(&FavoritesRequest {
            signed_in: true,
            ..request(SheetShown)
        }),
        vec![ListLocal, ListCloud, ListCategories]
    );
}

#[test]
fn a_picked_category_loads_and_is_remembered() {
    assert_eq!(
        effects(&request(CategoryPicked)),
        vec![
            LoadCategory,
            RefreshList,
            RememberCategory,
            ShowFab,
            CloseSheet
        ]
    );
    assert_eq!(
        effects(&request(SearchApplied)),
        vec![SearchCategory, RefreshList]
    );
}

#[test]
fn the_search_bar_hides_the_action_button_and_clears_the_selection() {
    assert_eq!(
        effects(&FavoritesRequest {
            expanded: true,
            ..request(SearchBarToggled)
        }),
        vec![HideFab, ClearSelection]
    );
    assert_eq!(effects(&request(SearchBarToggled)), vec![ShowFab]);
}

#[test]
fn only_the_local_favourites_shuffle() {
    assert_eq!(
        effects(&in_category(FabShown, LOCAL)),
        vec![OfferShuffle, OfferGoTo, OfferRefresh, OfferLastPage]
    );
    for category in [ALL, 0, 9] {
        assert_eq!(
            effects(&in_category(FabShown, category)),
            vec![OfferGoTo, OfferRefresh, OfferLastPage]
        );
    }
}

#[test]
fn the_action_buttons_move_the_list() {
    assert_eq!(effects(&request(ShuffleTapped)), vec![OpenRandomLocal]);
    assert_eq!(effects(&request(GoToTapped)), vec![PickDate]);
    assert_eq!(effects(&request(DateChosen)), vec![SeekDate, RefreshList]);
    assert_eq!(
        effects(&request(RefreshTapped)),
        vec![ResetPosition, RefreshList]
    );
    assert_eq!(
        effects(&request(ListPulled)),
        vec![ResetPosition, RefreshList]
    );
    assert_eq!(
        effects(&request(LastPageTapped)),
        vec![JumpToOldest, RefreshList]
    );
}

#[test]
fn a_selection_offers_select_all_download_delete_and_move() {
    assert_eq!(
        effects(&request(SelectionFabShown)),
        vec![OfferSelectAll, OfferDownload, OfferDelete, OfferMove]
    );
    assert_eq!(
        effects(&request(DownloadTapped)),
        vec![TakeSelection, DownloadSelection]
    );
}

#[test]
fn a_delete_takes_the_selection_before_it_asks() {
    assert_eq!(
        effects(&request(DeleteTapped)),
        vec![TakeSelection, ConfirmDelete]
    );
    assert_eq!(effects(&request(DeleteConfirmed)), vec![PlanDelete]);
    assert_eq!(
        effects(&refreshing(DeletePlanned)),
        vec![RunBatch, RefreshList]
    );
    assert_eq!(effects(&request(DeletePlanned)), vec![RunBatch]);
}

#[test]
fn a_move_lists_the_cloud_only_when_signed_in_and_runs_unless_it_changes_nothing() {
    assert_eq!(
        effects(&request(MoveTapped)),
        vec![ListLocal, PickDestination]
    );
    assert_eq!(
        effects(&signed_in(MoveTapped)),
        vec![ListLocal, ListCategories, PickDestination]
    );
    assert_eq!(
        effects(&request(DestinationPicked)),
        vec![TakeSelection, PlanMove]
    );
    assert_eq!(
        effects(&refreshing(MovePlanned)),
        vec![RunBatch, RefreshList]
    );
    assert_eq!(effects(&request(MovePlanned)), Vec::new());
}

#[test]
fn the_local_favourites_page_from_the_device_and_a_cloud_category_by_its_links() {
    assert_eq!(effects(&in_category(PagerShown, LOCAL)), vec![PageLocal]);
    for category in [ALL, 0, 9] {
        assert_eq!(
            effects(&in_category(PagerShown, category)),
            vec![PageCloud, DropRepeatedGalleries]
        );
    }
    assert_eq!(effects(&request(LocalSourceCreated)), vec![LoadAllLocal]);
    assert_eq!(
        effects(&FavoritesRequest {
            keyed: true,
            ..request(LocalSourceCreated)
        }),
        vec![LoadLocalMatches]
    );
    assert_eq!(effects(&request(CloudPageLoaded)), vec![RememberCategories]);
}

#[test]
fn a_request_carries_only_the_facts_its_step_reads() {
    assert!(rejected(&FavoritesRequest {
        version: 2,
        ..request(GoToTapped)
    }));
    assert!(rejected(&request(QueryShown)));
    assert!(rejected(&request(FabShown)));
    assert!(rejected(&in_category(QueryShown, -3)));
    assert!(rejected(&in_category(FabShown, 10)));
    assert!(rejected(&in_category(RefreshTapped, ALL)));
    assert!(rejected(&FavoritesRequest {
        keyed: true,
        ..request(SearchApplied)
    }));
    assert!(rejected(&FavoritesRequest {
        signed_in: true,
        ..request(CategoryPicked)
    }));
    assert!(rejected(&FavoritesRequest {
        expanded: true,
        ..in_category(FabShown, ALL)
    }));
    assert!(rejected(&refreshing(DeleteConfirmed)));
    assert!(rejected(&signed_in(DestinationPicked)));
    assert!(rejected(&in_category(DeleteTapped, LOCAL)));
    assert!(rejected(&request(PagerShown)));
    assert!(rejected(&in_category(PagerShown, 10)));
    assert!(rejected(&in_category(LocalSourceCreated, LOCAL)));
    assert!(rejected(&FavoritesRequest {
        keyed: true,
        ..request(CloudPageLoaded)
    }));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, FavoritesRequest)> {
    vec![
        ("shownLocal", shown(LOCAL, false)),
        ("shownLocalKeyword", shown(LOCAL, true)),
        ("shownCloud", shown(ALL, false)),
        ("shownCategory", shown(2, false)),
        ("shownCategoryKeyword", shown(2, true)),
        ("sheetSignedOut", request(SheetShown)),
        (
            "sheetSignedIn",
            FavoritesRequest {
                signed_in: true,
                ..request(SheetShown)
            },
        ),
        ("categoryPicked", request(CategoryPicked)),
        ("searchApplied", request(SearchApplied)),
        (
            "searchBarOpened",
            FavoritesRequest {
                expanded: true,
                ..request(SearchBarToggled)
            },
        ),
        ("searchBarClosed", request(SearchBarToggled)),
        ("fabLocal", in_category(FabShown, LOCAL)),
        ("fabCloud", in_category(FabShown, ALL)),
        ("fabCategory", in_category(FabShown, 2)),
        ("shuffle", request(ShuffleTapped)),
        ("goTo", request(GoToTapped)),
        ("dateChosen", request(DateChosen)),
        ("refresh", request(RefreshTapped)),
        ("pulled", request(ListPulled)),
        ("lastPage", request(LastPageTapped)),
        ("selectionFab", request(SelectionFabShown)),
        ("download", request(DownloadTapped)),
        ("delete", request(DeleteTapped)),
        ("deleteConfirmed", request(DeleteConfirmed)),
        ("deletePlanned", refreshing(DeletePlanned)),
        ("deletePlannedQuiet", request(DeletePlanned)),
        ("moveSignedOut", request(MoveTapped)),
        ("moveSignedIn", signed_in(MoveTapped)),
        ("destinationPicked", request(DestinationPicked)),
        ("movePlanned", refreshing(MovePlanned)),
        ("moveChangesNothing", request(MovePlanned)),
        ("pagerLocal", in_category(PagerShown, LOCAL)),
        ("pagerCloud", in_category(PagerShown, ALL)),
        ("pagerCategory", in_category(PagerShown, 2)),
        ("localAll", request(LocalSourceCreated)),
        (
            "localMatches",
            FavoritesRequest {
                keyed: true,
                ..request(LocalSourceCreated)
            },
        ),
        ("cloudPageLoaded", request(CloudPageLoaded)),
        (
            "badVersion",
            FavoritesRequest {
                version: 2,
                ..request(GoToTapped)
            },
        ),
        ("badCategory", in_category(FabShown, 10)),
        ("badFact", in_category(RefreshTapped, ALL)),
        ("badRefresh", refreshing(DeleteConfirmed)),
        ("badPager", request(PagerShown)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<FavoritesRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/favorites_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
