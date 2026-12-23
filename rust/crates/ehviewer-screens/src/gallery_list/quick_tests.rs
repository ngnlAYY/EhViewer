use std::sync::Arc;

use ehviewer_domain::destination::Destination;

use super::step_tests::loaded;
use super::tests::pumped;
use super::{Dialog, GalleryListModel, NameRejection, Notice, QuickRow, Title, query};
use crate::env::LoadError;
use crate::navigator::{Command, Model, Query};
use crate::testing::{Host, Wrote, quick_search, settle};

async fn home(host: &Arc<Host>) -> GalleryListModel {
    loaded(host, &Destination::HomePage, 0..5, None).await
}

fn saved(host: &Arc<Host>, rows: &[(i64, &str)]) {
    *host.searches.quick.lock().unwrap() = rows
        .iter()
        .zip(0..)
        .map(|((id, name), position)| quick_search(*id, name, position, query::HOME))
        .collect();
}

fn names(list: &GalleryListModel) -> Vec<String> {
    list.quick_sheet()
        .rows
        .into_iter()
        .map(|row| row.name)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_sheet_loads_the_saved_quick_searches_and_explains_them() {
    let host = Host::new();
    saved(&host, &[(1, "one"), (2, "two@5")]);
    let mut list = home(&host).await;
    assert!(!list.quick_sheet().loaded);
    assert!(list.quick_sheet().add_enabled);

    list.quick_sheet_shown();
    pumped(&mut list).await;
    let sheet = list.quick_sheet();
    assert!(sheet.loaded);
    assert_eq!(
        sheet.rows,
        [
            QuickRow {
                id: 1,
                name: "one".to_owned()
            },
            QuickRow {
                id: 2,
                name: "two@5".to_owned()
            }
        ]
    );
    assert_eq!(list.view().quick_searches, sheet);

    list.quick_help();
    assert_eq!(list.view().dialog, Some(Dialog::QuickSearchHelp));
    list.cancel_dialog();
}

#[tokio::test(start_paused = true)]
async fn the_add_button_waits_for_the_list_to_load() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = crate::gallery_list::tests::list(&host, &Destination::HomePage);
    assert!(!list.quick_sheet().add_enabled);
    settle().await;
    first
        .send(Ok(crate::testing::page(0..1, None, None)))
        .unwrap();
    pumped(&mut list).await;
    assert!(list.quick_sheet().add_enabled);
}

#[tokio::test(start_paused = true)]
async fn a_list_that_failed_to_load_cannot_be_saved() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut list = crate::gallery_list::tests::list(&host, &Destination::HomePage);
    settle().await;
    first.send(Err(LoadError::NoHits)).unwrap();
    pumped(&mut list).await;
    assert!(!list.quick_sheet().add_enabled);
}

#[tokio::test(start_paused = true)]
async fn a_list_of_one_category_is_named_after_it() {
    let host = Host::new();
    let mut category = query::blank(query::HOME);
    category.category = 2;
    let mut list = loaded(&host, &Destination::GalleryList(category), 0..5, None).await;
    list.quick_add_tapped(0);
    assert!(matches!(
        list.view().dialog,
        Some(Dialog::QuickSearchName {
            initial: Title::Category(2),
            ..
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn an_image_search_cannot_be_saved() {
    let host = Host::new();
    let mut image = query::blank(4);
    image.image_hash = Some("abc".to_owned());
    let mut list = loaded(&host, &Destination::GalleryList(image), 0..5, None).await;
    list.quick_add_tapped(0);
    assert_eq!(list.view().notice, Some(Notice::ImageSearchNotQuickSearch));
    assert_eq!(list.view().dialog, None);
    list.dismiss_notice();
    assert_eq!(list.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn adding_asks_for_a_name_and_keeps_the_dialog_until_the_name_is_usable() {
    let host = Host::new();
    saved(&host, &[(1, "mine@1")]);
    let mut list = home(&host).await;
    list.quick_sheet_shown();
    pumped(&mut list).await;

    // There is no row 9 to resume from.
    list.quick_add_tapped(9);
    assert_eq!(list.view().dialog, None);

    list.quick_add_tapped(0);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::QuickSearchName {
            initial: Title::Homepage,
            save_progress: true,
            rejection: None
        })
    );
    list.submit_quick_name("   ", true);
    assert!(matches!(
        list.view().dialog,
        Some(Dialog::QuickSearchName {
            rejection: Some(NameRejection::Empty),
            ..
        })
    ));
    list.submit_quick_name(" mine ", true);
    assert!(matches!(
        list.view().dialog,
        Some(Dialog::QuickSearchName {
            rejection: Some(NameRejection::Taken),
            ..
        })
    ));
    assert_eq!(host.searches.wrote(), [] as [_; 0]);

    list.submit_quick_name(" fresh ", false);
    list.submit_quick_name("again", false);
    assert!(list.view().dialog.is_some());
    pumped(&mut list).await;
    assert_eq!(list.view().dialog, None);
    assert_eq!(names(&list), ["mine@1", "fresh"]);
    assert_eq!(host.searches.wrote(), [Wrote::Added("fresh".to_owned())]);
    assert!(!*host.searches.save_progress.lock().unwrap());
}

#[tokio::test(start_paused = true)]
async fn the_name_dialog_starts_with_the_title_and_the_remembered_choice() {
    let host = Host::new();
    *host.searches.save_progress.lock().unwrap() = false;
    let mut cats = query::blank(query::HOME);
    cats.keyword = Some("cats".to_owned());
    let mut list = loaded(&host, &Destination::GalleryList(cats), 3..6, None).await;
    list.quick_add_tapped(0);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::QuickSearchName {
            initial: Title::Keyword("cats".to_owned()),
            save_progress: false,
            rejection: None
        })
    );

    list.submit_quick_name("cats", true);
    pumped(&mut list).await;
    // The cursor is one past the first gallery shown, so the search resumes at it.
    assert_eq!(names(&list), ["cats@4"]);
    assert!(*host.searches.save_progress.lock().unwrap());
}

#[tokio::test(start_paused = true)]
async fn a_store_that_refuses_the_quick_search_keeps_the_dialog() {
    let host = Host::new();
    *host.searches.refuse_add.lock().unwrap() = true;
    let mut list = home(&host).await;
    list.quick_add_tapped(0);
    list.submit_quick_name("x", false);
    pumped(&mut list).await;
    assert!(matches!(
        list.view().dialog,
        Some(Dialog::QuickSearchName {
            rejection: None,
            ..
        })
    ));
    assert_eq!(names(&list), Vec::<String>::new());
    list.cancel_dialog();
}

#[tokio::test(start_paused = true)]
async fn a_list_that_is_already_saved_is_named() {
    let host = Host::new();
    let mut same = quick_search(1, "kept@1", 0, query::HOME);
    same.query.category = -1;
    same.query.keyword = None;
    same.query.advanced_search = -1;
    same.query.minimum_rating = -1;
    same.query.page_from = -1;
    same.query.page_to = -1;
    host.searches.quick.lock().unwrap().push(same);
    let mut list = home(&host).await;
    list.quick_sheet_shown();
    pumped(&mut list).await;

    list.quick_add_tapped(0);
    assert_eq!(
        list.view().notice,
        Some(Notice::DuplicateQuickSearch("kept@1".to_owned()))
    );
    assert_eq!(list.view().dialog, None);
    // Resuming from another gallery is another quick search.
    list.quick_add_tapped(2);
    assert!(list.view().dialog.is_some());
}

#[tokio::test(start_paused = true)]
async fn a_swiped_quick_search_is_deleted_after_asking_and_the_rest_move_up() {
    let host = Host::new();
    saved(&host, &[(1, "a"), (2, "b"), (3, "c")]);
    let mut list = home(&host).await;
    list.quick_sheet_shown();
    pumped(&mut list).await;

    list.quick_delete_swiped(7);
    assert_eq!(list.view().dialog, None);
    list.quick_delete_swiped(1);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::DeleteQuickSearch {
            name: "b".to_owned()
        })
    );
    list.answer_quick_delete(false);
    assert_eq!(list.view().dialog, None);
    assert_eq!(names(&list), ["a", "b", "c"]);
    assert_eq!(host.searches.wrote(), [] as [_; 0]);

    list.quick_delete_swiped(1);
    list.answer_quick_delete(true);
    settle().await;
    assert_eq!(names(&list), ["a", "c"]);
    assert_eq!(host.searches.wrote(), [Wrote::Removed(2)]);
    list.answer_quick_delete(true);
    assert_eq!(names(&list), ["a", "c"]);
}

#[tokio::test(start_paused = true)]
async fn a_tapped_quick_search_replaces_the_list_and_closes_the_sheet() {
    let host = Host::new();
    saved(&host, &[(1, "a@77")]);
    let mut list = home(&host).await;
    list.quick_sheet_shown();
    pumped(&mut list).await;
    list.set_fab_hidden(true);
    *host.lists.options.lock().unwrap() = crate::env::SearchOptions {
        language: 2,
        ..crate::env::SearchOptions::default()
    };

    host.lists.pages.expect();
    list.quick_tapped(0);
    list.quick_tapped(5);
    assert!(!list.view().fabs.hidden);
    settle().await;
    let opened = host.lists.queries().pop().unwrap();
    assert_eq!(
        opened,
        Query {
            category: 0x3ff,
            keyword: Some("keyword 1".to_owned()),
            language: 2,
            advanced_search: 0,
            minimum_rating: 0,
            page_from: 0,
            page_to: 0,
            next: Some("77".to_owned()),
            ..query::blank(query::HOME)
        }
    );
    assert_eq!(list.pump(), [Command::CloseSideSheet]);
    assert_eq!(list.query, opened);
}

#[tokio::test(start_paused = true)]
async fn on_whats_hot_a_quick_search_opens_another_list() {
    let host = Host::new();
    let mut trending = quick_search(1, "hot", 0, query::HOME);
    trending.query.keyword = None;
    host.searches.quick.lock().unwrap().push(trending);
    let mut list = loaded(&host, &Destination::Whatshot, 0..2, None).await;
    list.quick_sheet_shown();
    pumped(&mut list).await;
    list.quick_tapped(0);
    let commands = list.pump();
    assert_eq!(commands.len(), 2);
    assert!(matches!(
        &commands[0],
        Command::Navigate {
            destination: Destination::GalleryList(query),
            single_top: false,
        } if query.mode == query::HOME && query.next.is_none()
    ));
    assert_eq!(commands[1], Command::CloseSideSheet);
    assert_eq!(list.query.mode, query::WHATS_HOT);
}

#[tokio::test(start_paused = true)]
async fn a_drag_stores_the_rows_it_moved() {
    let host = Host::new();
    saved(&host, &[(1, "a"), (2, "b"), (3, "c")]);
    let mut list = home(&host).await;
    list.quick_sheet_shown();
    pumped(&mut list).await;

    list.quick_moved(1, 1);
    list.quick_moved(0, 9);
    assert_eq!(host.searches.wrote(), [] as [_; 0]);
    list.quick_moved(0, 2);
    settle().await;
    assert_eq!(names(&list), ["b", "c", "a"]);
    assert_eq!(
        host.searches.wrote(),
        [Wrote::Order(vec![(2, 0), (3, 1), (1, 2)])]
    );
}
