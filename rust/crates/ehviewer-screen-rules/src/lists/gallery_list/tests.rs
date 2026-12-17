use super::{Action, Effect, Error, Keyword, Mode, Title, update};

use Action::{
    DateChosen, FabShown, GoToTapped, LastPageTapped, ListPulled, PageChosen, PageEntered,
    QueryShown, RefreshTapped, SearchApplied, ShuffleTapped, ToplistPicked,
};
use Effect::{
    AcceptPage, AskToplistPage, AwaitSearchBarClosed, ClearSearchField, CloseSheet,
    GoToToplistPage, JumpToLastToplistPage, JumpToOldest, LoadToplist, NewQuery,
    NewSubscriptionQuery, NoTitle, OfferGoTo, OfferLastPage, OfferRefresh, OfferShuffle, OpenList,
    PickDate, RefreshList, RejectInvalidNumber, RejectOutOfRange, RememberCategory,
    RememberToplist, ReplaceQuery, ResetRange, SeekDate, ShowFab, ShowKeyword, ShowTagKeyword,
    ShowUploaderKeyword, ShuffleRange, TitleAllTime, TitleAppName, TitleCategory, TitleHomepage,
    TitleKeyword, TitlePastMonth, TitlePastYear, TitleSubscription, TitleTag, TitleUploader,
    TitleWhatsHot, TitleYesterday,
};
use Mode::{ImageSearch, Normal as HOME, Subscription, Tag, Toplist, Uploader, WhatsHot};

const NONE: i32 = -1;
const DOUJINSHI: i32 = 0x2;
const ALL: i32 = 0x3ff;

fn effects(action: &Action) -> Vec<Effect> {
    update(action).expect("an accepted action")
}

fn shown(mode: Mode, keyword: Option<Keyword>, category: i32) -> Action {
    QueryShown {
        mode,
        keyword,
        category,
    }
}

fn text(text: &str) -> Keyword {
    Keyword::Text(text.to_owned())
}

/// A title without a keyword, category or advanced search.
const fn titled(mode: Mode) -> Title {
    Title {
        mode,
        keyword: None,
        category: NONE,
        advanced_search: -1,
        app_name: false,
    }
}

fn titled_with(mode: Mode, keyword: &str) -> Title {
    Title {
        keyword: Some(if keyword.is_empty() {
            Keyword::Empty
        } else {
            Keyword::Text(keyword.to_owned())
        }),
        ..titled(mode)
    }
}

fn title(title: &Title) -> Effect {
    let effects = effects(&Action::TitleShown(title.clone()));
    assert_eq!(effects.len(), 1, "{title:?}");
    effects[0]
}

#[test]
fn the_search_field_shows_the_query_as_the_search_bar_writes_it() {
    assert_eq!(
        effects(&shown(HOME, Some(text("a")), NONE)),
        vec![ShowKeyword]
    );
    assert_eq!(
        effects(&shown(Uploader, Some(text("a")), NONE)),
        vec![ShowUploaderKeyword]
    );
    assert_eq!(
        effects(&shown(Tag, Some(text("a")), NONE)),
        vec![ShowTagKeyword]
    );
    assert_eq!(
        effects(&shown(Toplist, Some(text("11")), NONE)),
        vec![ClearSearchField]
    );
    assert_eq!(
        effects(&shown(Subscription, Some(text("a")), NONE)),
        vec![ShowKeyword]
    );
    // An empty keyword is still quoted; only a missing one clears the field.
    assert_eq!(
        effects(&shown(Uploader, Some(Keyword::Empty), NONE)),
        vec![ShowUploaderKeyword]
    );
    assert_eq!(
        effects(&shown(Uploader, None, NONE)),
        vec![ClearSearchField]
    );
    assert_eq!(
        effects(&shown(HOME, None, DOUJINSHI)),
        vec![RememberCategory, ClearSearchField]
    );
    assert_eq!(
        effects(&shown(Tag, Some(text("a")), ALL)),
        vec![RememberCategory, ShowTagKeyword]
    );
}

#[test]
fn a_keyword_names_the_list_after_whats_hot() {
    assert_eq!(title(&titled(WhatsHot)), TitleWhatsHot);
    assert_eq!(title(&titled_with(WhatsHot, "alpha")), TitleWhatsHot);
    for (keyword, expected) in [
        ("11", TitleAllTime),
        ("12", TitlePastYear),
        ("13", TitlePastMonth),
        ("15", TitleYesterday),
        ("14", NoTitle),
    ] {
        assert_eq!(title(&titled_with(Toplist, keyword)), expected, "{keyword}");
    }
    assert_eq!(title(&titled_with(Tag, "female:glasses")), TitleTag);
    assert_eq!(title(&titled_with(Uploader, "alice")), TitleUploader);
    for mode in [HOME, ImageSearch, Subscription] {
        assert_eq!(title(&titled_with(mode, "alpha")), TitleKeyword);
    }
}

#[test]
fn without_a_keyword_the_home_list_and_subscriptions_are_named() {
    assert_eq!(title(&titled(HOME)), TitleHomepage);
    let app = Title {
        app_name: true,
        ..titled(HOME)
    };
    assert_eq!(title(&app), TitleAppName);
    assert_eq!(title(&titled_with(HOME, "")), TitleHomepage);
    assert_eq!(title(&titled(Subscription)), TitleSubscription);
    for mode in [Uploader, Tag, ImageSearch, Toplist] {
        assert_eq!(title(&titled(mode)), NoTitle);
    }
}

#[test]
fn otherwise_a_single_category_names_the_list() {
    let category = |category, advanced_search| Title {
        category,
        advanced_search,
        ..titled(HOME)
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
    for mode in [HOME, Uploader, Tag, ImageSearch] {
        assert_eq!(
            effects(&SearchApplied { mode }),
            vec![NewQuery, ReplaceQuery, RefreshList]
        );
    }
    assert_eq!(
        effects(&SearchApplied { mode: Subscription }),
        vec![NewSubscriptionQuery, ReplaceQuery, RefreshList]
    );
    for mode in [WhatsHot, Toplist] {
        assert_eq!(
            effects(&SearchApplied { mode }),
            vec![NewQuery, AwaitSearchBarClosed, OpenList]
        );
    }
}

#[test]
fn a_picked_toplist_is_remembered_loaded_and_the_sheet_closes() {
    assert_eq!(
        effects(&ToplistPicked),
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
    for mode in [HOME, Uploader, Tag] {
        assert_eq!(
            effects(&FabShown { mode }),
            vec![OfferShuffle, OfferRefresh, OfferGoTo, OfferLastPage]
        );
    }
    for mode in [ImageSearch, Subscription, Toplist] {
        assert_eq!(
            effects(&FabShown { mode }),
            vec![OfferRefresh, OfferGoTo, OfferLastPage]
        );
    }
    assert_eq!(effects(&FabShown { mode: WhatsHot }), vec![OfferRefresh]);
    assert_eq!(effects(&ShuffleTapped), vec![ShuffleRange, RefreshList]);
    assert_eq!(effects(&RefreshTapped), vec![ResetRange, RefreshList]);
    assert_eq!(effects(&ListPulled), vec![ResetRange, RefreshList]);
}

#[test]
fn go_to_asks_a_toplist_for_a_page_and_other_lists_for_a_date() {
    assert_eq!(effects(&GoToTapped { mode: Toplist }), vec![AskToplistPage]);
    for mode in [HOME, Uploader, Subscription] {
        assert_eq!(effects(&GoToTapped { mode }), vec![PickDate]);
    }
    assert_eq!(
        effects(&PageEntered { page: None }),
        vec![RejectInvalidNumber]
    );
    for page in [0, 201, -5, i32::MAX] {
        assert_eq!(
            effects(&PageEntered { page: Some(page) }),
            vec![RejectOutOfRange]
        );
    }
    for page in [1, 7, 200] {
        assert_eq!(effects(&PageEntered { page: Some(page) }), vec![AcceptPage]);
        assert_eq!(
            effects(&PageChosen { page }),
            vec![GoToToplistPage, RefreshList]
        );
    }
    assert_eq!(effects(&DateChosen), vec![SeekDate, RefreshList]);
}

#[test]
fn last_page_loads_a_toplists_last_page_or_the_oldest_galleries() {
    assert_eq!(
        effects(&LastPageTapped { mode: Toplist }),
        vec![JumpToLastToplistPage, RefreshList]
    );
    for mode in [HOME, Tag, Subscription] {
        assert_eq!(
            effects(&LastPageTapped { mode }),
            vec![JumpToOldest, RefreshList]
        );
    }
}

#[test]
fn a_chosen_page_outside_the_toplist_is_refused() {
    for page in [0, 201] {
        assert_eq!(
            update(&PageChosen { page }),
            Err(Error::PageOutOfRange(page))
        );
    }
    assert_eq!(
        Error::PageOutOfRange(0).to_string(),
        "page 0 is not a toplist page"
    );
}

#[test]
fn a_mode_code_names_one_of_the_seven_lists() {
    let modes = [
        HOME,
        Uploader,
        Tag,
        WhatsHot,
        ImageSearch,
        Subscription,
        Toplist,
    ];
    for (code, mode) in (0..).zip(modes) {
        assert_eq!(Mode::from_code(code), Some(mode));
    }
    assert_eq!(Mode::from_code(-1), None);
    assert_eq!(Mode::from_code(7), None);
}
