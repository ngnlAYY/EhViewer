use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;

use super::super::tests::{FACTS, PATIENCE, ready, signed_in, started, until};
use super::super::{Destination, DrawerDestination, EntryAccount, EntryActions, EntrySearch};
use super::{FavoritesDialog, FavoritesFab, FavoritesScreen};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, start_at};

fn gallery(gid: i64) -> GalleryItemSummary {
    GalleryItemSummary {
        title: format!("Fav {gid}"),
        token: format!("tok{gid}"),
        thumbnail_key: format!("f{gid}.jpg"),
        category: 2,
        posted: "2024-01-01 00:00".to_owned(),
        uploader: Some("user".to_owned()),
        rated: true,
        tags: vec!["language:english".to_owned()],
        page_count: 10,
        language: Some("English".to_owned()),
        favorite_slot: -1,
        favorite_name: Some("Local".to_owned()),
        favorite_note: Some("my note".to_owned()),
        ..GalleryItemSummary::sample(gid)
    }
}

#[test]
fn favorites_screen_covers_local_favorites_selection_search_dialogs_and_actions() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::status(404, "")));
    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(start_at(root.path(), &server.origin()).unwrap());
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
        if let Some(s) = screen.snapshot(0)
            && !s.items.is_empty()
        {
            break s;
        }
        notices.recv_timeout(PATIENCE).unwrap();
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
    assert!(screen.snapshot(0).unwrap().selecting);
    screen.fab(FavoritesFab::SelectAll);
    screen.fab(FavoritesFab::Download);
    let actions = EntryActions::open(&shell, entry);
    actions.pick_download_label(0, false);
    actions.dismiss();
    actions.dismiss_notice();

    screen.long_press(2);
    screen.fab(FavoritesFab::Move);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(FavoritesDialog::Move { .. })
    ));
    screen.cancel_dialog();
    screen.long_press(3);
    screen.fab(FavoritesFab::Delete);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(FavoritesDialog::ConfirmDelete { .. })
    ));
    screen.confirm_delete();
    screen.move_to(0);
    let search = EntrySearch::open(&shell, entry);
    let account = EntryAccount::open(&shell, entry);
    exercise_favorites_search_and_actions(&screen, &search, &account, &shell, &notices);
}

fn exercise_favorites_search_and_actions(
    screen: &FavoritesScreen,
    search: &EntrySearch,
    account: &EntryAccount,
    shell: &super::super::Shell,
    notices: &std::sync::mpsc::Receiver<super::super::tests::Notice>,
) {
    screen.set_fabs_hidden(true);
    screen.set_fabs_expanded(true);
    screen.set_fabs_expanded(false);
    search.set_expanded(true);
    search.set_text("R");
    loop {
        if let Some(s) = screen.snapshot(0)
            && !s.bar.suggestions.is_empty()
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    let deleted = screen.snapshot(0).unwrap().bar.suggestions[0]
        .keyword
        .clone();
    search.delete_suggestion(0);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(FavoritesDialog::DeleteSearch { .. })
    ));
    search.answer_delete(true);
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.dialog.is_none()
            && s.bar.suggestions.iter().all(|row| row.keyword != deleted)
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    search.set_text("Fav");
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.bar.suggestions.iter().any(|row| row.keyword == "Fav 1")
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    search.tap_suggestion(0);
    search.submit("Fav 1");
    let _ = screen.snapshot(0);
    search.submit("");
    search.open_image_search();
    assert!(shell.back());

    // Account button, category sheet, date & shuffle/refresh/last_page.
    account.tapped();
    account.sign_in_confirmed();
    account.reset_limits();
    account.dismiss_dialog();
    account.dismiss_notice();
    screen.sheet_opened();
    screen.pick_category(-1);
    let _ = screen.snapshot(0);
    screen.pick_category(0);
    screen.fab(FavoritesFab::GoTo);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(FavoritesDialog::Date { .. })
    ));
    screen.pick_date("2025-01-01");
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
        if request.target.starts_with("/favorites.php")
            && hits_server.fetch_add(1, Ordering::Relaxed) == 0
        {
            Reply::ok(FAVORITES_HTML.replace("ir irr", "ir"))
        } else {
            Reply::status(500, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(start_at(root.path(), &server.origin()).unwrap());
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
        if let Some(s) = screen.snapshot(0)
            && s.items.iter().any(|item| item.item.gid == 123_456)
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    screen.long_press(123_456);
    screen.fab(FavoritesFab::Delete);
    screen.confirm_delete();
    let failed = loop {
        if let Some(s) = screen.snapshot(0)
            && s.notice.is_some()
        {
            break s;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    assert!(failed.notice.is_some());
}
