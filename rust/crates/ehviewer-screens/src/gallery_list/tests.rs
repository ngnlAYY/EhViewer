use std::sync::Arc;

use ehviewer_domain::destination::Destination;
use ehviewer_thumbnail::request::Request;

use super::{
    Body, Fab, Footer, GalleryListModel, ListSaved, Mode, SearchHint, TOPLISTS, Title, query,
};
use crate::env::{Failure, LoadError};
use crate::navigator::{Command, Context, EntryId, Model, Saved, Target};
use crate::testing::{Host, gallery, page, settle};
use crate::view::Changes;

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

pub(super) fn list(host: &Arc<Host>, destination: &Target) -> GalleryListModel {
    GalleryListModel::new(&context(host), destination, None)
}

/// Lets the model's work finish and takes what it asks for.
pub(super) async fn pumped(list: &mut GalleryListModel) -> Vec<Command> {
    settle().await;
    list.pump()
}

fn offline() -> LoadError {
    LoadError::Failed(Failure::new("offline"))
}

fn gids(list: &GalleryListModel) -> Vec<i64> {
    list.rows()
        .iter()
        .map(|row| row.gallery.gallery_id)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_home_list_loads_its_first_page() {
    let host = Host::new();
    *host.lists.ex_hentai.lock().unwrap() = true;
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);

    let view = list.view();
    assert_eq!(
        (view.mode, view.body, view.title),
        (Mode::Normal, Body::Spinner, Title::AppName)
    );
    assert_eq!(view.search_hint, SearchHint::ExHentai);
    assert_eq!(
        view.fabs.buttons,
        [Fab::Shuffle, Fab::Refresh, Fab::GoTo, Fab::LastPage]
    );
    assert_eq!(
        (view.scroll_resets, view.pull_offered, view.toplists),
        (1, false, None)
    );

    settle().await;
    assert_eq!(host.lists.queries(), [query::blank(query::HOME)]);
    first.send(Ok(page(1..4, None, Some("3-1")))).unwrap();
    assert_eq!(pumped(&mut list).await, [] as [_; 0]);

    let view = list.view();
    assert_eq!(
        (view.body, view.footer, list.rows().len()),
        (Body::Rows, Footer::None, 3)
    );
    assert!(view.pull_offered);
    assert_eq!(gids(&list), [1, 2, 3]);
    assert_eq!(
        list.rows()[1].thumbnail,
        Request::gallery("key2", true, None)
    );
    assert_eq!(list.query(), &query::blank(query::HOME));
}

#[tokio::test(start_paused = true)]
async fn each_destination_starts_its_own_query() {
    let host = Host::new();
    *host.lists.toplist.lock().unwrap() = "13".to_owned();
    let mut seen = Vec::new();
    for destination in [
        Destination::Subscription,
        Destination::Whatshot,
        Destination::Toplist,
        Destination::Settings,
        Destination::GalleryList(query::toplist("12")),
    ] {
        host.lists.pages.expect();
        let list = list(&host, &destination);
        seen.push((
            list.query().mode,
            list.query().keyword.clone(),
            list.view().title,
        ));
    }
    assert_eq!(
        seen,
        [
            (5, None, Title::Subscription),
            (3, None, Title::WhatsHot),
            (6, Some("13".to_owned()), Title::PastMonth),
            (0, None, Title::AppName),
            (6, Some("12".to_owned()), Title::PastYear),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_toplist_offers_the_toplists_and_marks_the_one_it_shows() {
    let host = Host::new();
    host.lists.pages.expect();
    let list = list(&host, &Destination::Toplist);
    let entries = list.view().toplists.unwrap();
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.keyword)
            .collect::<Vec<_>>(),
        TOPLISTS
    );
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.selected)
            .collect::<Vec<_>>(),
        [true, false, false, false]
    );
    assert_eq!(
        entries
            .into_iter()
            .map(|entry| entry.title)
            .collect::<Vec<_>>(),
        [
            Title::AllTime,
            Title::PastYear,
            Title::PastMonth,
            Title::Yesterday
        ]
    );
    // What's hot has no go-to and no last page.
    host.lists.pages.expect();
    let whats_hot = self::list(&host, &Destination::Whatshot);
    assert_eq!(whats_hot.view().fabs.buttons, [Fab::Refresh]);
}

#[tokio::test(start_paused = true)]
async fn the_page_after_loads_when_a_row_nears_the_end_and_only_one_load_runs() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(0..30, None, Some("30-1")))).unwrap();
    pumped(&mut list).await;

    list.item_shown(5);
    assert_eq!(host.lists.queries().len(), 1);
    let append = host.lists.pages.expect();
    list.item_shown(29);
    list.item_shown(28);
    settle().await;
    assert_eq!(host.lists.queries().len(), 2);
    assert_eq!(host.lists.queries()[1].next.as_deref(), Some("30-1"));
    assert_eq!(list.view().footer, Footer::Loading);

    append.send(Ok(page(30..40, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.rows().len(), 40);
    assert_eq!(list.view().footer, Footer::None);
    list.item_shown(39);
    assert_eq!(host.lists.queries().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn the_page_before_loads_ahead_of_the_rows() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::GalleryList(query::blank(query::HOME)));
    settle().await;
    first.send(Ok(page(10..40, Some("9-0"), None))).unwrap();
    pumped(&mut list).await;
    let before = host.lists.pages.expect();
    list.item_shown(0);
    settle().await;
    assert_eq!(host.lists.queries()[1].previous.as_deref(), Some("9-0"));
    assert_eq!(host.lists.queries()[1].next, None);
    before.send(Ok(page(1..10, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(gids(&list)[..3], [1, 2, 3]);
    assert_eq!(list.rows().len(), 39);
}

#[tokio::test(start_paused = true)]
async fn a_toplist_pages_by_number_and_never_by_cursor() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut toplist = query::toplist("11");
    toplist.seek = Some("2".to_owned());
    let mut list = list(&host, &Destination::GalleryList(toplist));
    settle().await;
    // The site's own cursors are not the toplist's: the neighbours are.
    first.send(Ok(page(0..30, Some("x"), Some("y")))).unwrap();
    pumped(&mut list).await;

    let next = host.lists.pages.expect();
    list.item_shown(29);
    settle().await;
    assert_eq!(host.lists.queries()[1].seek.as_deref(), Some("3"));
    next.send(Ok(page(30..60, None, None))).unwrap();
    pumped(&mut list).await;

    let previous = host.lists.pages.expect();
    list.item_shown(0);
    settle().await;
    assert_eq!(host.lists.queries()[2].seek.as_deref(), Some("1"));
    previous.send(Ok(page(60..90, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.rows().len(), 90);
}

#[tokio::test(start_paused = true)]
async fn the_last_toplist_page_has_no_page_after_it() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut toplist = query::toplist("11");
    toplist.seek = Some("199".to_owned());
    let mut list = list(&host, &Destination::GalleryList(toplist));
    settle().await;
    first.send(Ok(page(0..30, None, None))).unwrap();
    pumped(&mut list).await;
    list.item_shown(29);
    assert_eq!(host.lists.queries().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_failed_first_load_shows_its_reason_and_retries() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Err(offline())).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.view().body, Body::Failed(offline()));
    assert!(!list.view().pull_offered);

    let again = host.lists.pages.expect();
    list.retry();
    settle().await;
    assert_eq!(list.view().body, Body::Spinner);
    again.send(Ok(page(0..0, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.view().body, Body::Empty);
    assert_eq!(list.view().scroll_resets, 2);
}

#[tokio::test(start_paused = true)]
async fn a_failed_page_after_shows_a_footer_unless_nothing_matched() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(0..30, None, Some("n")))).unwrap();
    pumped(&mut list).await;

    let failing = host.lists.pages.expect();
    list.item_shown(29);
    settle().await;
    failing.send(Err(offline())).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.view().footer, Footer::Failed(offline()));
    assert_eq!(list.rows().len(), 30);

    let nothing = host.lists.pages.expect();
    list.retry();
    settle().await;
    nothing.send(Err(LoadError::NoHits)).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.view().footer, Footer::None);
}

#[tokio::test(start_paused = true)]
async fn a_row_opens_its_gallery() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(7..9, None, None))).unwrap();
    pumped(&mut list).await;
    list.open(5);
    assert_eq!(list.pump(), [] as [_; 0]);
    list.open(1);
    assert_eq!(
        list.pump(),
        [Command::Navigate {
            destination: Destination::GalleryDetail {
                gid: 8,
                token: gallery(8).token,
                page: 0
            },
            single_top: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_covers_around_a_row_are_prefetched() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(0..30, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.prefetch(10, false), [5, 15]);
    assert_eq!(list.prefetch(10, true), [0, 20]);
    assert_eq!(list.prefetch(29, false), [24, 29]);
}

#[tokio::test(start_paused = true)]
async fn the_model_keeps_its_query_and_text_and_reads_the_pages_again() {
    let host = Host::new();
    host.lists.pages.expect();
    let mut tag = query::blank(2);
    tag.keyword = Some("artist:foo".to_owned());
    let list = GalleryListModel::new(
        &context(&host),
        &Destination::GalleryList(tag.clone()),
        None,
    );
    assert_eq!(list.view().search_text, "artist:foo$");
    let Saved::GalleryList(saved) = list.saved() else {
        panic!("a list keeps its query");
    };
    assert_eq!(
        saved,
        ListSaved {
            query: tag.clone(),
            search_text: "artist:foo$".to_owned()
        }
    );

    // The restored text is the user's, not the query's.
    host.lists.pages.expect();
    let restored = GalleryListModel::new(
        &context(&host),
        &Destination::HomePage,
        Some(&Saved::GalleryList(ListSaved {
            query: tag.clone(),
            search_text: "typed".to_owned(),
        })),
    );
    assert_eq!(restored.view().search_text, "typed");
    assert_eq!(restored.query(), &tag);
    host.lists.pages.expect();
    let other = GalleryListModel::new(&context(&host), &Destination::HomePage, Some(&Saved::Blank));
    assert_eq!(other.query(), &query::blank(query::HOME));
}

#[tokio::test(start_paused = true)]
async fn leaving_the_stack_cancels_the_load() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let list = list(&host, &Destination::HomePage);
    settle().await;
    drop(list);
    settle().await;
    assert!(first.send(Ok(page(0..1, None, None))).is_err());
}

#[tokio::test(start_paused = true)]
async fn a_mode_outside_the_list_modes_shows_as_the_home_list() {
    let host = Host::new();
    host.lists.pages.expect();
    let list = list(&host, &Destination::GalleryList(query::blank(9)));
    assert_eq!(list.view().mode, Mode::Normal);
}

#[tokio::test(start_paused = true)]
async fn the_title_names_what_the_query_asks_for() {
    let host = Host::new();
    *host.lists.translation.lock().unwrap() = Some(("namespace".to_owned(), "name".to_owned()));
    let mut cases = Vec::new();
    for (mode, keyword, category) in [
        (2, Some("artist:foo"), -1),
        (1, Some("someone"), -1),
        (0, Some("cats"), -1),
        (0, None, 2),
        (0, None, 3),
    ] {
        host.lists.pages.expect();
        let mut query = query::blank(mode);
        query.keyword = keyword.map(str::to_owned);
        query.category = category;
        cases.push(list(&host, &Destination::GalleryList(query)).view().title);
    }
    assert_eq!(
        cases,
        [
            Title::Tag("namespace：name".to_owned()),
            Title::Uploader("uploader:\"someone\"".to_owned()),
            Title::Keyword("cats".to_owned()),
            Title::Category(2),
            Title::None,
        ]
    );
    *host.lists.translation.lock().unwrap() = None;
    host.lists.pages.expect();
    let mut tag = query::blank(2);
    tag.keyword = Some("artist:foo".to_owned());
    assert_eq!(
        list(&host, &Destination::GalleryList(tag)).view().title,
        Title::Tag("artist:foo$".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn a_long_press_opens_the_action_sheet_and_favorite_changes_update_the_rows() {
    use crate::env::FavoriteChange;
    use crate::gallery_actions::{Choice, Sheet};

    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(1..4, None, None))).unwrap();
    pumped(&mut list).await;

    list.long_pressed(9);
    assert_eq!(list.view().actions.sheet, None);
    list.long_pressed(1);
    assert_eq!(
        list.view().actions.sheet,
        Some(Sheet::Actions {
            title: "gallery 2".to_owned(),
            actions: vec![Choice::Read, Choice::Download, Choice::Favorite],
        })
    );
    Model::actions(&mut list).unwrap().dismiss();
    assert_eq!(list.view().actions.sheet, None);

    host.details.publish(&FavoriteChange {
        gallery_id: 2,
        slot: 4,
        name: Some("Favorites 4".to_owned()),
        note: Some("n".to_owned()),
    });
    pumped(&mut list).await;
    assert_eq!(list.rows()[1].gallery.favorite_slot, 4);
    assert_eq!(list.rows()[0].gallery.favorite_slot, -2);
    list.long_pressed(1);
    assert!(matches!(
        list.view().actions.sheet,
        Some(Sheet::Actions { actions, .. }) if actions.contains(&Choice::Unfavorite)
    ));
}

#[tokio::test(start_paused = true)]
async fn an_ended_favorite_feed_leaves_the_rows_as_they_are() {
    use crate::env::FavoriteChange;

    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(1..3, None, None))).unwrap();
    pumped(&mut list).await;

    host.details.close_favorite_feeds();
    assert_eq!(pumped(&mut list).await, []);
    host.details.publish(&FavoriteChange {
        gallery_id: 2,
        slot: 4,
        name: None,
        note: None,
    });
    assert_eq!(pumped(&mut list).await, []);
    assert_eq!(list.rows()[1].gallery.favorite_slot, -2);
}

#[tokio::test(start_paused = true)]
async fn the_sheets_reader_command_and_permission_answer_pass_through_the_model() {
    use crate::gallery_actions::{Choice, PERMISSION_TAG};
    use crate::navigator::Answer;
    use ehviewer_effects::request::{Permission, Request as Platform};

    let host = Host::new();
    *host.downloads.asks_notifications.lock().unwrap() = true;
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(1..2, None, None))).unwrap();
    pumped(&mut list).await;

    list.long_pressed(0);
    Model::actions(&mut list).unwrap().pick(Choice::Download);
    assert_eq!(
        list.pump(),
        [Command::Platform {
            request: Platform::RequestPermission(Permission::Notifications),
            tag: PERMISSION_TAG
        }]
    );
    list.answered(PERMISSION_TAG, Answer::Done);
    assert_eq!(host.downloads.calls().len(), 1);
}
