use std::sync::Arc;

use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::destination::Destination;
use ehviewer_screen_rules::favorites::Category;
use ehviewer_thumbnail::request::Request;

use super::{
    Dialog, FabAction, FavoritesModel, FavoritesSaved, Name, Notice, Search, SheetRow, Title,
};
use crate::env::{CloudQuery, Details, Failure, FavoriteChange, LoadError};
use crate::gallery_detail::open_reader;
use crate::gallery_list::{Body, Footer};
use crate::navigator::{Command, Context, EntryId, Model, Saved};
use crate::search_bar::{SearchBar, Searching as _, Suggestion, SuggestionKind};
use crate::testing::{FavoriteCall as Call, Host, Wrote, cloud_page, gallery, settle};
use crate::view::{Changes, Since};

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

/// A host with 45 local favorites.
pub(super) fn host() -> Arc<Host> {
    let host = Host::new();
    host.favorites.fill_local(1..46);
    host
}

pub(super) async fn pumped(model: &mut FavoritesModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

/// The screen on the local favorites, its first page loaded.
pub(super) async fn local(host: &Arc<Host>) -> FavoritesModel {
    let mut model = FavoritesModel::new(&context(host), None);
    pumped(&mut model).await;
    model
}

/// The screen on `category` with the galleries 1 to 3 loaded; the next page
/// is `"c2"`.
pub(super) async fn cloud(host: &Arc<Host>, category: i32) -> FavoritesModel {
    host.favorites.remember_category(category);
    let first = host.favorites.cloud.expect();
    let mut model = FavoritesModel::new(&context(host), None);
    first.send(Ok(cloud_page(1..4, None, Some("c2")))).unwrap();
    pumped(&mut model).await;
    model
}

pub(super) fn ids(model: &FavoritesModel) -> Vec<i64> {
    model
        .rows()
        .iter()
        .map(|row| row.gallery.gallery_id)
        .collect()
}

pub(super) fn checked(model: &FavoritesModel) -> Vec<i64> {
    ids(model)
        .into_iter()
        .filter(|&gid| model.is_selected(gid))
        .collect()
}

pub(super) fn detail(gid: i64) -> Command {
    Command::Navigate {
        destination: Destination::GalleryDetail {
            gid,
            token: format!("token{gid}"),
            page: 0,
        },
        single_top: false,
    }
}

pub(super) fn offline() -> Failure {
    Failure::new("offline")
}

#[tokio::test(start_paused = true)]
async fn the_screen_opens_on_the_remembered_category() {
    let host = host();
    let model = local(&host).await;
    let view = model.view();
    assert_eq!(model.category(), Category::Local);
    assert_eq!(
        view.title,
        Title {
            name: Name::Local,
            keyword: None
        }
    );
    assert_eq!(
        view.search,
        Search {
            bar: SearchBar {
                image_search_offered: true,
                ..SearchBar::default()
            },
            text: String::new(),
            hint: Name::Local,
            locally: true
        }
    );
    assert_eq!(view.body, Body::Rows);
    assert_eq!(ids(&model), (1..21).collect::<Vec<_>>());
    assert_eq!(
        model.rows()[0].thumbnail,
        Request::gallery("key1", false, None)
    );
    assert!(view.position.keep_on_refresh);
    assert_eq!(
        (view.position.scroll_resets, view.position.search_bar_resets),
        (0, 1)
    );
    assert_eq!(
        view.fab.actions,
        [
            FabAction::Shuffle,
            FabAction::GoTo,
            FabAction::Refresh,
            FabAction::LastPage
        ]
    );
    assert!(view.drawer_swipe && !view.selecting);
    assert_eq!(host.favorites.calls(), [Call::Local(None, 0)]);
}

#[tokio::test(start_paused = true)]
async fn the_local_favorites_page_twenty_at_a_time() {
    let host = host();
    let mut model = local(&host).await;
    model.item_shown(0);
    assert_eq!(ids(&model).len(), 20);
    model.item_shown(5);
    pumped(&mut model).await;
    assert_eq!(ids(&model).len(), 40);
    model.item_shown(30);
    pumped(&mut model).await;
    assert_eq!(ids(&model), (1..46).collect::<Vec<_>>());
    assert_eq!(
        host.favorites.calls(),
        [
            Call::Local(None, 0),
            Call::Local(None, 20),
            Call::Local(None, 40)
        ]
    );
    model.item_shown(40);
    assert_eq!(host.favorites.calls().len(), 3);
    assert_eq!(model.view().footer, Footer::None);
}

#[tokio::test(start_paused = true)]
async fn an_empty_list_and_a_failed_load_show_their_body() {
    let host = Host::new();
    let mut model = local(&host).await;
    assert_eq!(model.view().body, Body::Empty);

    *host.favorites.local_failure.lock().unwrap() = Some(offline());
    model.pull();
    pumped(&mut model).await;
    assert_eq!(
        model.view().body,
        Body::Failed(LoadError::Failed(offline()))
    );
    *host.favorites.local_failure.lock().unwrap() = None;
    host.favorites.fill_local(1..3);
    model.retry();
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Rows);
    assert_eq!(ids(&model), [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn a_blank_keyword_loads_every_local_favorite_and_a_word_narrows_them() {
    let host = host();
    let mut model = local(&host).await;
    model.search_applied("gallery 4");
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(
        view.title,
        Title {
            name: Name::Local,
            keyword: Some("gallery 4".to_owned())
        }
    );
    assert_eq!(view.position.search_bar_resets, 2);
    assert_eq!(ids(&model), [4, 40, 41, 42, 43, 44, 45]);

    model.search_applied("  ");
    pumped(&mut model).await;
    assert_eq!(model.view().title.keyword, None);
    assert_eq!(ids(&model).len(), 20);
    assert_eq!(
        host.favorites.calls()[1..],
        [
            Call::Local(Some("gallery 4".to_owned()), 0),
            Call::Local(None, 0)
        ]
    );
    model.search_applied("");
    pumped(&mut model).await;
    assert_eq!(model.view().position.search_bar_resets, 4);
}

#[tokio::test(start_paused = true)]
async fn a_cloud_category_pages_by_links_and_remembers_the_categories() {
    let host = host();
    let mut model = cloud(&host, 3).await;
    let view = model.view();
    assert_eq!(model.category(), Category::Cloud(3));
    assert_eq!(view.title.name, Name::Category("Shelf 3".to_owned()));
    assert!(!view.search.locally && !view.position.keep_on_refresh);
    assert_eq!(view.position.scroll_resets, 1);
    assert_eq!(view.position.search_bar_resets, 0);
    assert_eq!(
        view.fab.actions,
        [FabAction::GoTo, FabAction::Refresh, FabAction::LastPage]
    );
    assert_eq!(ids(&model), [1, 2, 3]);

    let more = host.favorites.cloud.expect();
    model.item_shown(1);
    assert_eq!(model.view().footer, Footer::Loading);
    more.send(Ok(cloud_page(2..6, Some("c1"), None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2, 3, 4, 5]);
    assert_eq!(model.view().footer, Footer::None);
    let calls = host.favorites.calls();
    assert_eq!(
        calls[0],
        Call::Cloud(CloudQuery {
            category: 3,
            keyword: None,
            navigation: Navigation::default()
        })
    );
    assert_eq!(calls[1], Call::Remember((1..11).map(|n| n * 10).collect()));
    assert_eq!(
        calls[2],
        Call::Cloud(CloudQuery {
            category: 3,
            keyword: None,
            navigation: Navigation {
                next: Some("c2".to_owned()),
                ..Navigation::default()
            }
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_page_after_the_rows_can_be_retried() {
    let host = host();
    let mut model = cloud(&host, -1).await;
    assert_eq!(model.view().title.name, Name::Cloud);
    let failing = host.favorites.cloud.expect();
    model.item_shown(2);
    failing.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().footer,
        Footer::Failed(LoadError::Failed(offline()))
    );
    let again = host.favorites.cloud.expect();
    model.retry();
    again.send(Ok(cloud_page(4..6, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2, 3, 4, 5]);
}

#[tokio::test(start_paused = true)]
async fn a_gallery_an_earlier_page_listed_is_dropped() {
    let host = host();
    let mut model = cloud(&host, 0).await;
    let more = host.favorites.cloud.expect();
    model.item_shown(2);
    more.send(Ok(cloud_page(3..6, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2, 3, 4, 5]);

    let reload = host.favorites.cloud.expect();
    model.fab_tapped(FabAction::Refresh);
    reload.send(Ok(cloud_page(1..3, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn the_category_sheet_lists_the_places_with_their_counts() {
    let host = host();
    let mut model = local(&host).await;
    let sheet = model.view().sheet;
    assert_eq!(sheet.len(), 12);
    assert_eq!(
        sheet[0],
        SheetRow {
            category: Category::Local,
            name: Name::Local,
            count: 45,
            selected: true
        }
    );
    assert_eq!(
        sheet[1],
        SheetRow {
            category: Category::All,
            name: Name::Cloud,
            count: 550,
            selected: false
        }
    );
    assert_eq!(sheet[4].name, Name::Category("Shelf 2".to_owned()));
    assert_eq!(sheet[4].count, 30);
    assert_eq!(sheet[11].category, Category::Cloud(9));

    *host.favorites.signed_in.lock().unwrap() = false;
    host.favorites.names.lock().unwrap().clear();
    host.favorites.counts.lock().unwrap().clear();
    assert_eq!(model.view().sheet.len(), 12);
    model.sheet_opened();
    assert_eq!(model.view().sheet.len(), 1);
    *host.favorites.signed_in.lock().unwrap() = true;
    model.sheet_opened();
    let sheet = model.view().sheet;
    assert_eq!(sheet[2].name, Name::Category(String::new()));
    assert_eq!(sheet[2].count, 0);
    *host.favorites.cloud_count.lock().unwrap() = -4;
    model.sheet_opened();
    assert_eq!(model.view().sheet[1].count, 0);
}

#[tokio::test(start_paused = true)]
async fn picking_a_category_loads_it_remembers_it_and_closes_the_sheet() {
    let host = host();
    let mut model = local(&host).await;
    model.set_fab_hidden(true);
    let drawn = model.base.changes().revision();
    model.set_fab_hidden(true);
    assert_eq!(model.base.changes().revision(), drawn);
    model.search_text_changed("old");
    assert!(model.view().fab.hidden);
    assert_eq!(model.view().search.text, "old");
    let first = host.favorites.cloud.expect();
    model.pick_category(Category::Cloud(7));
    first.send(Ok(cloud_page(10..12, None, None))).unwrap();
    let commands = pumped(&mut model).await;
    assert_eq!(commands, [Command::CloseSideSheet]);
    let view = model.view();
    assert!(!view.fab.hidden);
    assert_eq!(view.search.text, "");
    assert_eq!(view.title.name, Name::Category("Shelf 7".to_owned()));
    assert_eq!(ids(&model), [10, 11]);
    assert_eq!(host.favorites.recent_now(), 7);
    assert!(view.sheet[9].selected);
    assert_eq!(host.favorites.calls()[1], Call::Recent(7));

    let local = Category::Local;
    model.pick_category(local);
    pumped(&mut model).await;
    assert_eq!(host.favorites.recent_now(), -2);
    assert_eq!(model.view().title.name, Name::Local);
}

#[tokio::test(start_paused = true)]
async fn a_search_loads_the_category_with_its_keyword() {
    let host = host();
    let mut model = cloud(&host, 2).await;
    let search = host.favorites.cloud.expect();
    model.search_applied("tag");
    search.send(Ok(cloud_page(7..8, None, None))).unwrap();
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(view.title.keyword.as_deref(), Some("tag"));
    assert_eq!(ids(&model), [7]);
    assert_eq!(
        host.favorites.calls().last().unwrap(),
        &Call::Remember((1..11).map(|n| n * 10).collect())
    );
    assert!(host.favorites.calls().iter().any(|call| matches!(
        call,
        Call::Cloud(CloudQuery { keyword: Some(keyword), category: 2, .. }) if keyword == "tag"
    )));
}

#[tokio::test(start_paused = true)]
async fn the_action_buttons_move_the_cursors_and_reload() {
    let host = host();
    let mut model = cloud(&host, 1).await;

    let seek = host.favorites.cloud.expect();
    model.fab_tapped(FabAction::GoTo);
    assert_eq!(model.view().dialog, Some(Dialog::Date));
    model.pick_date("2026-01-02");
    seek.send(Ok(cloud_page(1..2, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().dialog, None);
    let Some(Call::Cloud(query)) = host
        .favorites
        .calls()
        .into_iter()
        .rev()
        .find(|call| matches!(call, Call::Cloud(_)))
    else {
        panic!("a cloud load");
    };
    assert_eq!(query.navigation.seek.as_deref(), Some("2026-01-02"));
    assert_eq!(query.navigation.next.as_deref(), Some("2"));
    model.pick_date("2026-01-03");

    let last = host.favorites.cloud.expect();
    model.fab_tapped(FabAction::LastPage);
    last.send(Ok(cloud_page(1..2, None, None))).unwrap();
    pumped(&mut model).await;
    let Some(Call::Cloud(query)) = host
        .favorites
        .calls()
        .into_iter()
        .rev()
        .find(|call| matches!(call, Call::Cloud(_)))
    else {
        panic!("a cloud load");
    };
    assert_eq!(query.navigation.previous.as_deref(), Some("1"));

    let start = host.favorites.cloud.expect();
    model.fab_tapped(FabAction::Refresh);
    start.send(Ok(cloud_page(1..2, None, None))).unwrap();
    pumped(&mut model).await;
    let Some(Call::Cloud(query)) = host
        .favorites
        .calls()
        .into_iter()
        .rev()
        .find(|call| matches!(call, Call::Cloud(_)))
    else {
        panic!("a cloud load");
    };
    assert_eq!(query.navigation, Navigation::default());
}

#[tokio::test(start_paused = true)]
async fn a_pull_shows_the_indicator_until_the_load_settles() {
    let host = host();
    let mut model = cloud(&host, 4).await;
    let pulled = host.favorites.cloud.expect();
    model.pull();
    let view = model.view();
    assert!(view.refreshing);
    assert_eq!(view.body, Body::Rows);
    pulled.send(Ok(cloud_page(1..3, None, None))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().refreshing);
    assert_eq!(ids(&model), [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn the_search_bar_hides_the_buttons_and_clears_the_selection() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(2);
    assert_eq!(checked(&model), [2]);
    model.set_search_expanded(true);
    let view = model.view();
    assert!(view.search.bar.expanded && !view.drawer_swipe);
    assert!(!view.selecting);
    model.set_fab_hidden(false);
    model.set_search_expanded(true);
    assert!(model.view().fab.hidden);
    model.set_search_expanded(false);
    let view = model.view();
    assert!(!view.fab.hidden && view.drawer_swipe);
}

#[tokio::test(start_paused = true)]
async fn the_search_bar_suggests_the_recorded_searches_and_records_a_search() {
    let host = host();
    *host.searches.history.lock().unwrap() = vec!["gallery".to_owned()];
    let mut model = local(&host).await;
    model.set_search_expanded(true);
    pumped(&mut model).await;
    assert_eq!(
        model.view().search.bar.suggestions,
        [Suggestion {
            kind: SuggestionKind::History,
            keyword: "gallery".to_owned(),
            hint: None,
        }]
    );
    model.suggestion_tapped(0);
    assert_eq!(model.view().search.text, "gallery");
    model.search_submitted(" gallery  4 ");
    pumped(&mut model).await;
    let view = model.view();
    assert!(!view.search.bar.expanded && !view.fab.hidden);
    assert_eq!(view.title.keyword.as_deref(), Some("gallery 4"));
    assert_eq!(
        host.searches.wrote(),
        [Wrote::Record("gallery 4".to_owned())]
    );
    assert_eq!(ids(&model), [4, 40, 41, 42, 43, 44, 45]);
}

#[tokio::test(start_paused = true)]
async fn the_shuffle_button_opens_a_random_local_favorite() {
    let host = host();
    let mut model = local(&host).await;
    model.fab_tapped(FabAction::Shuffle);
    assert_eq!(model.pump(), [] as [_; 0]);
    *host.favorites.random.lock().unwrap() = Some(gallery(9));
    model.fab_tapped(FabAction::Shuffle);
    assert_eq!(model.pump(), [detail(9)]);
}

#[tokio::test(start_paused = true)]
async fn the_prefetch_names_the_covers_around_a_row() {
    let host = host();
    let model = local(&host).await;
    let places = model.prefetch(0, false);
    assert!(places.contains(&0));
    assert!(model.prefetch(10, true).len() >= places.len());
}

#[tokio::test(start_paused = true)]
async fn the_category_and_query_survive_a_restart() {
    let host = host();
    let mut model = cloud(&host, 5).await;
    let search = host.favorites.cloud.expect();
    model.search_text_changed("tag");
    model.search_applied("tag");
    search.send(Ok(cloud_page(1..2, None, Some("c9")))).unwrap();
    pumped(&mut model).await;
    let saved = model.saved();
    assert_eq!(
        saved,
        Saved::Favorites(FavoritesSaved {
            category: Category::Cloud(5),
            keyword: Some("tag".to_owned()),
            navigation: Navigation::default(),
            search_text: "tag".to_owned(),
        })
    );

    let restored = host.favorites.cloud.expect();
    let mut model = FavoritesModel::new(&context(&host), Some(&saved));
    restored.send(Ok(cloud_page(5..6, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.category(), Category::Cloud(5));
    assert_eq!(model.view().search.text, "tag");
    assert_eq!(ids(&model), [5]);
    let mut loads = host
        .favorites
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Cloud(query) => Some(query),
            _ => None,
        });
    assert_eq!(loads.next_back().unwrap().keyword.as_deref(), Some("tag"));
}

#[tokio::test(start_paused = true)]
async fn another_screens_saved_state_and_an_unknown_category_start_on_the_local_favorites() {
    let host = host();
    host.favorites.remember_category(42);
    let mut model = FavoritesModel::new(&context(&host), Some(&Saved::Blank));
    pumped(&mut model).await;
    assert_eq!(model.category(), Category::Local);
}

#[tokio::test(start_paused = true)]
async fn the_opening_of_a_reader_records_the_visit() {
    let host = host();
    let mut model = local(&host).await;
    model.open_reader(3);
    let page = host.details.read_page(3);
    assert_eq!(model.pump(), [open_reader(&gallery(3), page)]);
    assert_eq!(*host.details.history.lock().unwrap(), [3]);
    model.open_reader(99);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_notice_stays_until_it_is_dismissed() {
    let host = host();
    let mut model = local(&host).await;
    model.notice = Some(Notice::Failed(offline()));
    assert!(model.view().notice.is_some());
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_platform_answer_changes_nothing() {
    let host = host();
    let mut model = local(&host).await;
    let before = model.view();
    model.answered(1, crate::navigator::Answer::Done);
    assert_eq!(model.view(), before);
}

#[tokio::test(start_paused = true)]
async fn accessors_search_bar_and_pull_retry_cover_remaining_favorites_paths() {
    let host = host();
    *host.searches.history.lock().unwrap() = vec!["alpha".to_owned(), "beta".to_owned()];
    host.lists.display.lock().unwrap().show_progress = true;
    *host.details.read.lock().unwrap() = 2;
    let mut model = cloud(&host, 3).await;

    assert!(model.account().is_some() && model.actions().is_some());
    assert!(model.search().is_some());
    assert!(!model.display().grid);
    assert!(!model.downloaded(1));
    assert_eq!(model.read_progress(1), Some(3));
    assert!(!model.is_selected(1));
    model.long_press(1);
    assert!(model.is_selected(1));
    model.tap(1);
    assert!(!model.is_selected(1));

    // Search bar expand, text change, tap, delete confirm/cancel.
    model.set_search_expanded(true);
    pumped(&mut model).await;
    assert!(model.view().search.bar.expanded);
    model.search_text_changed("a");
    pumped(&mut model).await;
    model.suggestion_tapped(0);
    pumped(&mut model).await;

    model.set_search_expanded(true);
    model.search_text_changed("");
    pumped(&mut model).await;
    model.suggestion_delete_tapped(1);
    assert!(matches!(
        model.view().dialog,
        Some(Dialog::DeleteSearch { .. })
    ));
    model.answer_search_delete(false);
    assert_eq!(model.view().dialog, None);
    model.suggestion_delete_tapped(1);
    model.answer_search_delete(true);
    pumped(&mut model).await;
    model.set_search_expanded(false);

    // Pull refresh with failed page triggers RetryFailed and then HideRefreshing.
    let fail = host.favorites.cloud.expect();
    model.pull();
    fail.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    let retry = host.favorites.cloud.expect();
    model.pull();
    retry.send(Ok(cloud_page(1..2, None, None))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().refreshing);

    // Cover handles_back / back for search bar, expanded FAB, and default false, plus read_pages on_resume.
    assert!(!model.handles_back());
    assert!(!model.back());
    model.set_search_expanded(true);
    assert!(model.handles_back());
    assert!(model.back());
    model.toggle_menu(true);
    assert!(model.handles_back());
    assert!(model.back());
    assert!(!model.handles_back());
    *host.details.read.lock().unwrap() = 5;
    model.on_resume();
    assert_eq!(model.read_progress(1), Some(6));
}

#[tokio::test(start_paused = true)]
async fn a_selection_marks_only_the_rows_it_flips() {
    let host = host();
    let mut model = local(&host).await;
    let held = model.row_changes().revision();
    model.long_press(2);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![1]));
}

#[tokio::test(start_paused = true)]
async fn a_favorite_change_elsewhere_reloads_the_loaded_local_list() {
    let host = host();
    let mut model = local(&host).await;
    model.item_shown(19);
    pumped(&mut model).await;
    host.favorites.fill_local(2..46);
    host.details.publish(&FavoriteChange {
        gallery_id: 1,
        slot: -2,
        name: None,
        note: None,
    });
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Rows);
    pumped(&mut model).await;
    assert_eq!(ids(&model), (2..42).collect::<Vec<_>>());
    assert_eq!(host.favorites.limits.lock().unwrap().last(), Some(&40));
    assert_eq!(model.view().position.scroll_resets, 0);
}
