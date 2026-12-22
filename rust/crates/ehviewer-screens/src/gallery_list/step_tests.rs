use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::destination::Destination;

use super::tests::{list, pumped};
use super::{Body, Dialog, Fab, GalleryListModel, PageRejection, Title, query};
use crate::env::{Advanced, Failure, LoadError, SearchOptions};
use crate::navigator::{Command, Model, Query};
use crate::testing::{Host, page, settle};

/// A list that has loaded `gids` as its first page.
pub(super) async fn loaded(
    host: &Arc<Host>,
    destination: &Destination<Query>,
    gids: std::ops::Range<i64>,
    next: Option<&str>,
) -> GalleryListModel {
    let first = host.lists.pages.expect();
    let mut list = list(host, destination);
    settle().await;
    first.send(Ok(page(gids, None, next))).unwrap();
    pumped(&mut list).await;
    list
}

#[tokio::test(start_paused = true)]
async fn the_refresh_button_loads_from_the_start() {
    let host = Host::new();
    let mut cursor = query::blank(query::HOME);
    cursor.next = Some("30-1".to_owned());
    cursor.range = 4;
    let mut list = loaded(&host, &Destination::GalleryList(cursor), 0..5, None).await;
    let again = host.lists.pages.expect();
    list.fab_tapped(Fab::Refresh);
    settle().await;
    let reloaded = host.lists.queries().pop().unwrap();
    assert_eq!((reloaded.next, reloaded.range), (None, 0));
    assert_eq!(list.view().scroll_resets, 2);
    again.send(Ok(page(9..10, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.rows().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_shuffle_button_loads_from_a_random_range() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..5, None).await;
    host.lists.pages.expect();
    list.set_fab_expanded(true);
    assert!(list.view().fabs.expanded);
    list.fab_tapped(Fab::Shuffle);
    settle().await;
    assert_eq!(host.lists.queries().pop().unwrap().range, 42);
    assert!(!list.view().fabs.expanded);
}

#[tokio::test(start_paused = true)]
async fn the_action_buttons_redraw_only_when_they_change() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..5, None).await;
    let drawn = list.base.changes().revision();
    list.set_fab_hidden(false);
    list.set_fab_expanded(false);
    assert_eq!(list.base.changes().revision(), drawn);
    list.set_fab_hidden(true);
    list.set_fab_expanded(true);
    assert_eq!(list.base.changes().revision(), drawn + 2);
    list.set_fab_hidden(true);
    list.set_fab_expanded(true);
    assert_eq!(list.base.changes().revision(), drawn + 2);
}

#[tokio::test(start_paused = true)]
async fn the_toplist_asks_for_a_page_and_keeps_the_dialog_for_a_wrong_one() {
    let host = Host::new();
    let mut toplist = query::toplist("11");
    toplist.seek = Some("4".to_owned());
    let mut list = loaded(&host, &Destination::GalleryList(toplist), 0..5, None).await;
    list.submit_page("3");
    assert_eq!(list.view().dialog, None);

    list.fab_tapped(Fab::GoTo);
    let asking = |rejection| {
        Some(Dialog::Page {
            current: 5,
            pages: 200,
            rejection,
        })
    };
    assert_eq!(list.view().dialog, asking(None));
    list.submit_page("page");
    assert_eq!(
        list.view().dialog,
        asking(Some(PageRejection::InvalidNumber))
    );
    list.submit_page("201");
    assert_eq!(list.view().dialog, asking(Some(PageRejection::OutOfRange)));
    list.submit_page("0");
    assert_eq!(list.view().dialog, asking(Some(PageRejection::OutOfRange)));
    assert_eq!(host.lists.queries().len(), 1);

    let target = host.lists.pages.expect();
    list.submit_page(" 7 ");
    assert_eq!(list.view().dialog, None);
    settle().await;
    assert_eq!(host.lists.queries()[1].seek.as_deref(), Some("6"));
    target.send(Ok(page(5..6, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.rows().len(), 1);

    list.fab_tapped(Fab::GoTo);
    list.cancel_dialog();
    assert_eq!(list.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_last_toplist_page_is_the_two_hundredth() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::Toplist, 0..5, None).await;
    host.lists.pages.expect();
    list.fab_tapped(Fab::LastPage);
    settle().await;
    assert_eq!(host.lists.queries()[1].seek.as_deref(), Some("199"));
}

#[tokio::test(start_paused = true)]
async fn any_other_list_asks_for_a_date_and_seeks_it() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..5, None).await;
    list.pick_date("2026-05-01");
    assert_eq!(host.lists.queries().len(), 1);

    list.fab_tapped(Fab::GoTo);
    assert_eq!(list.view().dialog, Some(Dialog::Date));
    host.lists.pages.expect();
    list.pick_date("2026-05-01");
    assert_eq!(list.view().dialog, None);
    settle().await;
    let seek = host.lists.queries().pop().unwrap();
    assert_eq!(
        (seek.next.as_deref(), seek.seek.as_deref()),
        (Some("2"), Some("2026-05-01"))
    );
}

#[tokio::test(start_paused = true)]
async fn the_last_page_of_any_other_list_is_its_oldest_galleries() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..5, Some("5-1")).await;
    host.lists.pages.expect();
    list.fab_tapped(Fab::LastPage);
    settle().await;
    let oldest = host.lists.queries().pop().unwrap();
    assert_eq!((oldest.previous.as_deref(), oldest.next), (Some("1"), None));
}

#[tokio::test(start_paused = true)]
async fn a_search_replaces_the_query_with_the_stored_options() {
    let host = Host::new();
    *host.lists.options.lock().unwrap() = SearchOptions {
        category: 5,
        language: 1,
        advanced: Advanced {
            flags: 2,
            minimum_rating: 3,
            page_from: 10,
            page_to: 20,
        },
    };
    let mut list = loaded(&host, &Destination::HomePage, 0..5, None).await;
    host.lists.pages.expect();
    list.search_applied("cats");
    settle().await;
    let searched = host.lists.queries().pop().unwrap();
    assert_eq!(
        searched,
        query::search("cats", false, &host.lists.search_options_now())
    );
    let view = list.view();
    assert_eq!(
        (view.search_text, view.title, view.body),
        (
            "cats".to_owned(),
            Title::Keyword("cats".to_owned()),
            Body::Spinner
        )
    );
    assert_eq!(host.lists.options.lock().unwrap().category, 5);
}

#[tokio::test(start_paused = true)]
async fn a_search_in_the_subscriptions_stays_in_them() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::Subscription, 0..5, None).await;
    host.lists.pages.expect();
    list.search_applied("cats");
    settle().await;
    assert_eq!(
        host.lists.queries().pop().unwrap().mode,
        query::SUBSCRIPTION
    );
}

#[tokio::test(start_paused = true)]
async fn a_search_on_a_toplist_opens_another_list_once_the_search_bar_closed() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::Toplist, 0..5, None).await;
    list.search_applied("cats");
    assert_eq!(pumped(&mut list).await, [] as [_; 0]);
    tokio::time::advance(
        super::SEARCH_BAR_CLOSE
            .checked_sub(Duration::from_millis(1))
            .unwrap(),
    )
    .await;
    assert_eq!(pumped(&mut list).await, [] as [_; 0]);
    tokio::time::advance(Duration::from_millis(1)).await;
    assert_eq!(
        pumped(&mut list).await,
        [Command::Navigate {
            destination: Destination::GalleryList(query::search(
                "cats",
                false,
                &host.lists.search_options_now()
            )),
            single_top: false
        }]
    );
    assert_eq!(list.query().mode, query::TOPLIST);
    assert_eq!(host.lists.queries().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn picking_a_toplist_loads_it_remembers_it_and_closes_the_sheet() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::Toplist, 0..5, None).await;
    list.set_fab_hidden(true);
    assert!(list.view().fabs.hidden);
    host.lists.pages.expect();
    list.pick_toplist("15");
    settle().await;
    assert_eq!(*host.lists.toplist.lock().unwrap(), "15");
    assert_eq!(host.lists.queries().pop().unwrap(), query::toplist("15"));
    let view = list.view();
    assert_eq!((view.title, view.fabs.hidden), (Title::Yesterday, false));
    assert_eq!(list.pump(), [Command::CloseSideSheet]);
}

#[tokio::test(start_paused = true)]
async fn the_search_field_shows_the_query_and_the_category_is_remembered() {
    let host = Host::new();
    let mut cases = Vec::new();
    for (mode, keyword, category) in [
        (1, Some("someone"), 7),
        (2, Some("artist:foo bar"), -1),
        (0, Some("cats"), -1),
        (6, Some("11"), -1),
        (0, None, -1),
    ] {
        host.lists.pages.expect();
        let mut query = query::blank(mode);
        query.keyword = keyword.map(str::to_owned);
        query.category = category;
        let list = list(&host, &Destination::GalleryList(query));
        cases.push(list.view().search_text);
    }
    assert_eq!(
        cases,
        [
            "uploader:\"someone\"",
            "artist:\"foo bar$\"",
            "cats",
            "",
            ""
        ]
    );
    assert_eq!(host.lists.options.lock().unwrap().category, 7);
}

#[tokio::test(start_paused = true)]
async fn a_pull_at_the_start_reloads_and_hides_the_indicator_when_the_loads_settle() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..5, None).await;
    assert!(list.view().pull_offered);
    let again = host.lists.pages.expect();
    list.pull();
    settle().await;
    let view = list.view();
    assert_eq!(
        (view.refreshing, view.body, view.pull_offered),
        (true, Body::Rows, false)
    );
    assert_eq!(view.scroll_resets, 1);
    again.send(Ok(page(8..9, None, None))).unwrap();
    pumped(&mut list).await;
    assert!(!list.view().refreshing);
    assert_eq!(list.rows().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_pull_below_the_start_retries_what_failed() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::GalleryList(query::blank(query::HOME)));
    settle().await;
    first.send(Ok(page(10..40, Some("9-0"), None))).unwrap();
    pumped(&mut list).await;
    let failing = host.lists.pages.expect();
    list.item_shown(0);
    settle().await;
    failing
        .send(Err(LoadError::Failed(Failure::new("offline"))))
        .unwrap();
    pumped(&mut list).await;
    assert_eq!(host.lists.queries().len(), 2);

    let retry = host.lists.pages.expect();
    list.pull();
    settle().await;
    assert!(list.view().refreshing);
    assert_eq!(host.lists.queries().len(), 3);
    retry.send(Ok(page(1..10, None, None))).unwrap();
    pumped(&mut list).await;
    assert!(!list.view().refreshing);
    assert_eq!(list.rows().len(), 39);
}

#[tokio::test(start_paused = true)]
async fn a_pull_with_nothing_to_retry_waits_for_the_next_load() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::GalleryList(query::blank(query::HOME)));
    settle().await;
    first
        .send(Ok(page(10..40, Some("9-0"), Some("40-1"))))
        .unwrap();
    pumped(&mut list).await;
    list.pull();
    assert!(list.view().refreshing);
    let append = host.lists.pages.expect();
    list.item_shown(39);
    settle().await;
    assert!(!list.view().refreshing);
    append.send(Ok(page(40..41, None, None))).unwrap();
    pumped(&mut list).await;
}

#[tokio::test(start_paused = true)]
async fn a_reload_drops_the_answer_of_the_load_it_superseded() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..30, Some("30-1")).await;
    let stale = host.lists.pages.expect();
    list.item_shown(29);
    settle().await;
    let fresh = host.lists.pages.expect();
    list.fab_tapped(Fab::Refresh);
    settle().await;
    fresh.send(Ok(page(100..102, None, None))).unwrap();
    stale.send(Ok(page(30..60, None, None))).unwrap();
    pumped(&mut list).await;
    // The superseded load's answer never lands.
    assert_eq!(list.rows().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn back_collapses_the_open_action_buttons_before_anything_else() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..5, None).await;
    assert!(!list.handles_back());
    assert!(!list.back());
    list.set_fab_expanded(true);
    assert!(list.handles_back());
    assert!(list.back());
    assert!(!list.view().fabs.expanded);
    assert!(!list.handles_back());
    assert!(!list.back());
}
