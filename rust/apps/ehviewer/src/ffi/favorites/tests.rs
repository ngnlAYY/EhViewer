use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;

use super::super::tests::{FACTS, ready, signed_in, started, until};
use super::super::{Destination, DrawerDestination};
use super::{FavoritesDialog, FavoritesFab, FavoritesScreen};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};

fn gallery(gid: i64) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id: gid,
        title: format!("Fav {gid}"),
        token: format!("tok{gid}"),
        title_japanese: None,
        thumbnail_key: format!("f{gid}.jpg"),
        category: 2,
        posted: "2024-01-01 00:00".to_owned(),
        uploader: Some("user".to_owned()),
        disowned: false,
        rating: 4.5,
        rated: true,
        tags: vec!["language:english".to_owned()],
        page_count: 10,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language: Some("English".to_owned()),
        favorite_slot: -1,
        favorite_name: Some("Local".to_owned()),
        favorite_note: Some("my note".to_owned()),
    }
}

#[test]
fn favorites_screen_covers_local_favorites_selection_search_dialogs_and_actions() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::status(404, "")));
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path()).with_routes(routes(&server.origin()));
    let services = Arc::new(Services::start(&desktop).unwrap());
    services.wait_for_background();
    signed_in(&services);
    services
        .data
        .add_local_favorites(&[gallery(1), gallery(2), gallery(3)])
        .unwrap();
    services.data.put_read_page(1, 2).unwrap();
    let history = services.search_history.as_ref().unwrap();
    history.record("Fav 1").unwrap();
    history.record("RemoveMe").unwrap();

    let begun = Arc::clone(&services);
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, None));
    until(&shell, &notices, ready);
    shell.select(DrawerDestination::Favourites);
    let snap = until(&shell, &notices, |s| {
        s.stack
            .last()
            .is_some_and(|e| matches!(e.destination, Destination::Favourites))
    });
    let entry = snap.stack.last().unwrap().id;
    let screen = FavoritesScreen::open(&shell, entry);

    let first = loop {
        if let Some(s) = screen.snapshot()
            && !s.items.is_empty()
        {
            break s;
        }
        notices.recv_timeout(Duration::from_secs(10)).unwrap();
    };
    assert_eq!(first.items.len(), 3);
    assert_ne!(screen.prefetch(0), [] as [_; 0]);
    assert_eq!(screen.prefetch(999), [] as [_; 0]);
    screen.item_shown(0);
    screen.retry();
    screen.pull();

    // Selection, download label, move, delete, FAB actions.
    screen.long_press(1);
    screen.tap(2);
    assert!(screen.snapshot().unwrap().selecting);
    screen.fab(FavoritesFab::SelectAll);
    screen.fab(FavoritesFab::Download);
    screen.pick_download_label(0, false);
    screen.dismiss_sheet();
    screen.dismiss_sheet_notice();

    screen.long_press(2);
    screen.fab(FavoritesFab::Move);
    if matches!(
        screen.snapshot().unwrap().dialog,
        Some(FavoritesDialog::Move { .. })
    ) {
        screen.cancel_dialog();
    }
    screen.long_press(3);
    screen.fab(FavoritesFab::Delete);
    assert!(matches!(
        screen.snapshot().unwrap().dialog,
        Some(FavoritesDialog::ConfirmDelete { .. })
    ));
    screen.confirm_delete();
    screen.move_to(0);
    exercise_favorites_search_and_actions(&screen, &shell, &notices);
}

fn exercise_favorites_search_and_actions(
    screen: &FavoritesScreen,
    shell: &super::super::Shell,
    notices: &std::sync::mpsc::Receiver<super::super::tests::Notice>,
) {
    screen.set_fabs_hidden(true);
    screen.set_fabs_expanded(true);
    screen.set_fabs_expanded(false);
    screen.set_search_expanded(true);
    screen.set_search_text("R");
    loop {
        if let Some(s) = screen.snapshot()
            && !s.bar.suggestions.is_empty()
        {
            break;
        }
        notices.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    screen.delete_suggestion(0);
    let _ = screen.snapshot();
    if matches!(
        screen.snapshot().unwrap().dialog,
        Some(FavoritesDialog::DeleteSearch { .. })
    ) {
        screen.answer_search_delete(true);
    }
    screen.set_search_text("Fav");
    let _ = notices.recv_timeout(Duration::from_secs(2));
    screen.tap_suggestion(0);
    screen.submit("Fav 1");
    let _ = screen.snapshot();
    screen.submit("");
    screen.open_image_search();
    assert!(shell.back());

    // Account button, category sheet, date & shuffle/refresh/last_page.
    screen.account_tapped();
    screen.sign_in_confirmed();
    screen.reset_limits();
    screen.dismiss_account_dialog();
    screen.dismiss_account_notice();
    screen.pick_category(-1);
    let _ = screen.snapshot();
    screen.pick_category(0);
    screen.fab(FavoritesFab::GoTo);
    if matches!(
        screen.snapshot().unwrap().dialog,
        Some(FavoritesDialog::Date { .. })
    ) {
        screen.pick_date("2025-01-01");
    }
    screen.fab(FavoritesFab::LastPage);
    screen.fab(FavoritesFab::Refresh);
    screen.pick_category(-2);
    screen.fab(FavoritesFab::Shuffle);
    if shell.snapshot().stack.len() > 2 {
        assert!(shell.back());
    }
    screen.tap(1);
    if shell.snapshot().stack.len() > 2 {
        assert!(shell.back());
    }
    screen.dismiss_notice();
}

#[test]
fn cloud_favorites_delete_failure_shows_notice() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    const FAVORITES_HTML: &str =
        include_str!("../../../../../crates/ehviewer-net/test_data/gallery_favorites.html");

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_server = Arc::clone(&hits);
    let server = runtime.block_on(Server::start(move |request| {
        if request.starts_with("/favorites.php") && hits_server.fetch_add(1, Ordering::Relaxed) == 0
        {
            Reply::ok(FAVORITES_HTML.replace("ir irr", "ir"))
        } else {
            Reply::status(500, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path()).with_routes(routes(&server.origin()));
    let services = Arc::new(Services::start(&desktop).unwrap());
    services.wait_for_background();
    signed_in(&services);
    services
        .settings
        .change(|preferences| {
            preferences.set(
                ehviewer_domain::settings::catalog::HAS_SIGNED_IN
                    .key
                    .to_owned(),
                ehviewer_preferences::preferences::Value::Boolean(true),
            );
        })
        .unwrap();
    let begun = Arc::clone(&services);
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, None));
    until(&shell, &notices, ready);
    shell.select(DrawerDestination::Favourites);
    let snap = until(&shell, &notices, |s| {
        s.stack
            .last()
            .is_some_and(|e| matches!(e.destination, Destination::Favourites))
    });
    let screen = FavoritesScreen::open(&shell, snap.stack.last().unwrap().id);
    screen.pick_category(0);
    loop {
        if let Some(s) = screen.snapshot()
            && s.items.iter().any(|item| item.item.gid == 123_456)
        {
            break;
        }
        notices.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    screen.long_press(123_456);
    screen.fab(FavoritesFab::Delete);
    screen.confirm_delete();
    let failed = loop {
        if let Some(s) = screen.snapshot()
            && s.notice.is_some()
        {
            break s;
        }
        notices.recv_timeout(Duration::from_secs(5)).unwrap();
    };
    assert!(failed.notice.is_some());
}
