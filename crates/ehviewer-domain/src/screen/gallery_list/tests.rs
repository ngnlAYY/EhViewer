use super::{
    GalleryListAction, GalleryListEffect, GalleryListPlan, GalleryListRequest, ListKeyword,
    build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use GalleryListAction::{
    DateChosen, FabShown, GoToTapped, LastPageTapped, ListPulled, PageChosen, PageEntered,
    QueryShown, RefreshTapped, SearchApplied, ShuffleTapped, TitleShown, ToplistPicked,
};
use GalleryListEffect::{
    AcceptPage, AskToplistPage, AwaitSearchBarClosed, ClearSearchField, CloseSheet,
    GoToToplistPage, JumpToLastToplistPage, JumpToOldest, LoadToplist, NewQuery,
    NewSubscriptionQuery, NoTitle, OfferGoTo, OfferLastPage, OfferRefresh, OfferShuffle, OpenList,
    PickDate, RefreshList, RejectInvalidNumber, RejectOutOfRange, RememberCategory,
    RememberToplist, ReplaceQuery, ResetRange, SeekDate, ShowFab, ShowKeyword, ShowTagKeyword,
    ShowUploaderKeyword, ShuffleRange, TitleAllTime, TitleAppName, TitleCategory, TitleHomepage,
    TitleKeyword, TitlePastMonth, TitlePastYear, TitleSubscription, TitleTag, TitleUploader,
    TitleWhatsHot, TitleYesterday,
};

const HOME: i32 = 0;
const UPLOADER: i32 = 1;
const TAG: i32 = 2;
const WHATS_HOT: i32 = 3;
const IMAGE_SEARCH: i32 = 4;
const SUBSCRIPTION: i32 = 5;
const TOPLIST: i32 = 6;
const NONE: i32 = -1;
const DOUJINSHI: i32 = 0x2;
const ALL: i32 = 0x3ff;

const fn request(action: GalleryListAction) -> GalleryListRequest {
    GalleryListRequest {
        version: 1,
        action,
        mode: None,
        keyword: None,
        toplist: None,
        category: None,
        advanced_search: None,
        app_name: false,
        page: None,
    }
}

fn in_mode(action: GalleryListAction, mode: i32) -> GalleryListRequest {
    GalleryListRequest {
        mode: Some(mode),
        ..request(action)
    }
}

fn shown(mode: i32, keyword: Option<ListKeyword>, category: i32) -> GalleryListRequest {
    GalleryListRequest {
        keyword,
        category: Some(category),
        ..in_mode(QueryShown, mode)
    }
}

/// A title request without a keyword, category or advanced search.
fn titled(mode: i32) -> GalleryListRequest {
    GalleryListRequest {
        category: Some(NONE),
        advanced_search: Some(-1),
        ..in_mode(TitleShown, mode)
    }
}

fn titled_with(mode: i32, keyword: &str) -> GalleryListRequest {
    GalleryListRequest {
        keyword: Some(if keyword.is_empty() {
            ListKeyword::Empty
        } else {
            ListKeyword::Text
        }),
        toplist: (mode == TOPLIST && !keyword.is_empty()).then(|| keyword.to_owned()),
        ..titled(mode)
    }
}

fn paged(action: GalleryListAction, page: Option<i32>) -> GalleryListRequest {
    GalleryListRequest {
        page,
        ..request(action)
    }
}

fn effects(request: &GalleryListRequest) -> Vec<GalleryListEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "galleryList")
    );
    let GalleryListPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn title(request: &GalleryListRequest) -> GalleryListEffect {
    let effects = effects(request);
    assert_eq!(effects.len(), 1, "{request:?}");
    effects[0]
}

fn rejected(request: &GalleryListRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error == Some(RustError::Error("Invalid gallery list request".to_owned()))
}

#[test]
fn the_search_field_shows_the_query_as_the_search_bar_writes_it() {
    let text = Some(ListKeyword::Text);
    assert_eq!(effects(&shown(HOME, text, NONE)), vec![ShowKeyword]);
    assert_eq!(
        effects(&shown(UPLOADER, text, NONE)),
        vec![ShowUploaderKeyword]
    );
    assert_eq!(effects(&shown(TAG, text, NONE)), vec![ShowTagKeyword]);
    assert_eq!(effects(&shown(TOPLIST, text, NONE)), vec![ClearSearchField]);
    assert_eq!(effects(&shown(SUBSCRIPTION, text, NONE)), vec![ShowKeyword]);
    // An empty keyword is still quoted; only a missing one clears the field.
    let empty = Some(ListKeyword::Empty);
    assert_eq!(
        effects(&shown(UPLOADER, empty, NONE)),
        vec![ShowUploaderKeyword]
    );
    assert_eq!(
        effects(&shown(UPLOADER, None, NONE)),
        vec![ClearSearchField]
    );
    assert_eq!(
        effects(&shown(HOME, None, DOUJINSHI)),
        vec![RememberCategory, ClearSearchField]
    );
    assert_eq!(
        effects(&shown(TAG, text, ALL)),
        vec![RememberCategory, ShowTagKeyword]
    );
}

#[test]
fn a_keyword_names_the_list_after_whats_hot() {
    assert_eq!(title(&titled(WHATS_HOT)), TitleWhatsHot);
    assert_eq!(title(&titled_with(WHATS_HOT, "alpha")), TitleWhatsHot);
    for (keyword, expected) in [
        ("11", TitleAllTime),
        ("12", TitlePastYear),
        ("13", TitlePastMonth),
        ("15", TitleYesterday),
        ("14", NoTitle),
    ] {
        assert_eq!(title(&titled_with(TOPLIST, keyword)), expected, "{keyword}");
    }
    assert_eq!(title(&titled_with(TAG, "female:glasses")), TitleTag);
    assert_eq!(title(&titled_with(UPLOADER, "alice")), TitleUploader);
    for mode in [HOME, IMAGE_SEARCH, SUBSCRIPTION] {
        assert_eq!(title(&titled_with(mode, "alpha")), TitleKeyword);
    }
}

#[test]
fn without_a_keyword_the_home_list_and_subscriptions_are_named() {
    assert_eq!(title(&titled(HOME)), TitleHomepage);
    let app = GalleryListRequest {
        app_name: true,
        ..titled(HOME)
    };
    assert_eq!(title(&app), TitleAppName);
    assert_eq!(title(&titled_with(HOME, "")), TitleHomepage);
    assert_eq!(title(&titled(SUBSCRIPTION)), TitleSubscription);
    for mode in [UPLOADER, TAG, IMAGE_SEARCH, TOPLIST] {
        assert_eq!(title(&titled(mode)), NoTitle);
    }
}

#[test]
fn otherwise_a_single_category_names_the_list() {
    let category = |category, advanced_search| GalleryListRequest {
        category: Some(category),
        advanced_search: Some(advanced_search),
        ..in_mode(TitleShown, HOME)
    };
    assert_eq!(title(&category(DOUJINSHI, -1)), TitleCategory);
    assert_eq!(title(&category(DOUJINSHI | 0x4, -1)), NoTitle);
    assert_eq!(title(&category(ALL, -1)), NoTitle);
    assert_eq!(title(&category(0, -1)), NoTitle);
    // Advanced search off a home list without a category: no name either.
    assert_eq!(title(&category(NONE, 0x7)), NoTitle);
    assert_eq!(title(&category(i32::MIN, -1)), TitleCategory);
}

#[test]
fn a_search_opens_another_list_from_a_toplist_or_whats_hot() {
    for mode in [HOME, UPLOADER, TAG, IMAGE_SEARCH] {
        assert_eq!(
            effects(&in_mode(SearchApplied, mode)),
            vec![NewQuery, ReplaceQuery, RefreshList]
        );
    }
    assert_eq!(
        effects(&in_mode(SearchApplied, SUBSCRIPTION)),
        vec![NewSubscriptionQuery, ReplaceQuery, RefreshList]
    );
    for mode in [WHATS_HOT, TOPLIST] {
        assert_eq!(
            effects(&in_mode(SearchApplied, mode)),
            vec![NewQuery, AwaitSearchBarClosed, OpenList]
        );
    }
}

#[test]
fn a_picked_toplist_is_remembered_loaded_and_the_sheet_closes() {
    assert_eq!(
        effects(&request(ToplistPicked)),
        vec![
            RememberToplist,
            LoadToplist,
            RefreshList,
            ShowFab,
            CloseSheet
        ]
    );
}

#[test]
fn the_action_buttons_depend_on_the_list() {
    for mode in [HOME, UPLOADER, TAG] {
        assert_eq!(
            effects(&in_mode(FabShown, mode)),
            vec![OfferShuffle, OfferRefresh, OfferGoTo, OfferLastPage]
        );
    }
    for mode in [IMAGE_SEARCH, SUBSCRIPTION, TOPLIST] {
        assert_eq!(
            effects(&in_mode(FabShown, mode)),
            vec![OfferRefresh, OfferGoTo, OfferLastPage]
        );
    }
    assert_eq!(effects(&in_mode(FabShown, WHATS_HOT)), vec![OfferRefresh]);
    assert_eq!(
        effects(&request(ShuffleTapped)),
        vec![ShuffleRange, RefreshList]
    );
    assert_eq!(
        effects(&request(RefreshTapped)),
        vec![ResetRange, RefreshList]
    );
    assert_eq!(effects(&request(ListPulled)), vec![ResetRange, RefreshList]);
}

#[test]
fn go_to_asks_a_toplist_for_a_page_and_other_lists_for_a_date() {
    assert_eq!(effects(&in_mode(GoToTapped, TOPLIST)), vec![AskToplistPage]);
    for mode in [HOME, UPLOADER, SUBSCRIPTION] {
        assert_eq!(effects(&in_mode(GoToTapped, mode)), vec![PickDate]);
    }
    assert_eq!(
        effects(&paged(PageEntered, None)),
        vec![RejectInvalidNumber]
    );
    for page in [0, 201, -5, i32::MAX] {
        assert_eq!(
            effects(&paged(PageEntered, Some(page))),
            vec![RejectOutOfRange]
        );
    }
    for page in [1, 7, 200] {
        assert_eq!(effects(&paged(PageEntered, Some(page))), vec![AcceptPage]);
        assert_eq!(
            effects(&paged(PageChosen, Some(page))),
            vec![GoToToplistPage, RefreshList]
        );
    }
    assert_eq!(effects(&request(DateChosen)), vec![SeekDate, RefreshList]);
}

#[test]
fn last_page_loads_a_toplists_last_page_or_the_oldest_galleries() {
    assert_eq!(
        effects(&in_mode(LastPageTapped, TOPLIST)),
        vec![JumpToLastToplistPage, RefreshList]
    );
    for mode in [HOME, TAG, SUBSCRIPTION] {
        assert_eq!(
            effects(&in_mode(LastPageTapped, mode)),
            vec![JumpToOldest, RefreshList]
        );
    }
}

#[test]
fn requests_with_facts_their_action_does_not_read_are_rejected() {
    assert!(rejected(&GalleryListRequest {
        version: 2,
        ..request(ShuffleTapped)
    }));
    for action in [
        QueryShown,
        TitleShown,
        SearchApplied,
        FabShown,
        GoToTapped,
        LastPageTapped,
    ] {
        assert!(rejected(&request(action)), "{action:?} without a mode");
    }
    assert!(rejected(&in_mode(FabShown, -1)));
    assert!(rejected(&in_mode(FabShown, 7)));
    assert!(rejected(&in_mode(ShuffleTapped, HOME)));
    // A query's facts belong to the query's two actions.
    assert!(rejected(&in_mode(QueryShown, HOME)));
    assert!(rejected(&GalleryListRequest {
        advanced_search: Some(-1),
        ..shown(HOME, None, NONE)
    }));
    assert!(rejected(&GalleryListRequest {
        app_name: true,
        ..shown(HOME, None, NONE)
    }));
    assert!(rejected(&GalleryListRequest {
        category: None,
        ..titled(HOME)
    }));
    assert!(rejected(&GalleryListRequest {
        advanced_search: None,
        ..titled(HOME)
    }));
    for action in [SearchApplied, FabShown] {
        assert!(rejected(&GalleryListRequest {
            keyword: Some(ListKeyword::Text),
            ..in_mode(action, HOME)
        }));
        assert!(rejected(&GalleryListRequest {
            category: Some(NONE),
            ..in_mode(action, HOME)
        }));
    }
    // The toplist's keyword comes exactly with a toplist title that has one.
    assert!(rejected(&GalleryListRequest {
        toplist: None,
        ..titled_with(TOPLIST, "11")
    }));
    assert!(rejected(&GalleryListRequest {
        toplist: Some("11".to_owned()),
        ..titled_with(HOME, "11")
    }));
    assert!(rejected(&GalleryListRequest {
        toplist: Some("11".to_owned()),
        ..titled(TOPLIST)
    }));
    assert!(rejected(&GalleryListRequest {
        toplist: Some("11".to_owned()),
        keyword: Some(ListKeyword::Text),
        ..shown(TOPLIST, None, NONE)
    }));
    // Only the page dialog reads a page, and a chosen page must be one.
    assert!(rejected(&paged(DateChosen, Some(1))));
    assert!(rejected(&GalleryListRequest {
        page: Some(1),
        ..in_mode(GoToTapped, TOPLIST)
    }));
    assert!(rejected(&paged(PageChosen, None)));
    assert!(rejected(&paged(PageChosen, Some(0))));
    assert!(rejected(&paged(PageChosen, Some(201))));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, GalleryListRequest)> {
    let text = Some(ListKeyword::Text);
    vec![
        ("shownHome", shown(HOME, None, NONE)),
        ("shownKeyword", shown(HOME, text, NONE)),
        ("shownUploader", shown(UPLOADER, text, NONE)),
        ("shownTag", shown(TAG, text, NONE)),
        ("shownToplist", shown(TOPLIST, text, NONE)),
        ("shownCategory", shown(HOME, None, DOUJINSHI)),
        ("titleHomepage", titled(HOME)),
        (
            "titleAppName",
            GalleryListRequest {
                app_name: true,
                ..titled(HOME)
            },
        ),
        ("titleWhatsHot", titled(WHATS_HOT)),
        ("titleSubscription", titled(SUBSCRIPTION)),
        ("titleAllTime", titled_with(TOPLIST, "11")),
        ("titlePastYear", titled_with(TOPLIST, "12")),
        ("titlePastMonth", titled_with(TOPLIST, "13")),
        ("titleYesterday", titled_with(TOPLIST, "15")),
        ("titleTag", titled_with(TAG, "female:glasses")),
        ("titleUploader", titled_with(UPLOADER, "alice")),
        ("titleKeyword", titled_with(HOME, "sample")),
        (
            "titleCategory",
            GalleryListRequest {
                category: Some(DOUJINSHI),
                ..titled(HOME)
            },
        ),
        ("noTitle", titled(UPLOADER)),
        ("toplistPicked", request(ToplistPicked)),
        ("searchHome", in_mode(SearchApplied, HOME)),
        ("searchSubscription", in_mode(SearchApplied, SUBSCRIPTION)),
        ("searchToplist", in_mode(SearchApplied, TOPLIST)),
        ("fabHome", in_mode(FabShown, HOME)),
        ("fabToplist", in_mode(FabShown, TOPLIST)),
        ("fabWhatsHot", in_mode(FabShown, WHATS_HOT)),
        ("shuffle", request(ShuffleTapped)),
        ("refresh", request(RefreshTapped)),
        ("pulled", request(ListPulled)),
        ("goToToplist", in_mode(GoToTapped, TOPLIST)),
        ("goToDate", in_mode(GoToTapped, HOME)),
        ("pageNotANumber", paged(PageEntered, None)),
        ("pageOutOfRange", paged(PageEntered, Some(201))),
        ("pageAccepted", paged(PageEntered, Some(5))),
        ("pageChosen", paged(PageChosen, Some(5))),
        ("dateChosen", request(DateChosen)),
        ("lastPageToplist", in_mode(LastPageTapped, TOPLIST)),
        ("lastPage", in_mode(LastPageTapped, HOME)),
        (
            "badVersion",
            GalleryListRequest {
                version: 2,
                ..request(ShuffleTapped)
            },
        ),
        ("badMode", in_mode(FabShown, 7)),
        ("badFact", in_mode(ShuffleTapped, HOME)),
        ("badPage", paged(PageChosen, Some(0))),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<GalleryListRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/gallery_list_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
