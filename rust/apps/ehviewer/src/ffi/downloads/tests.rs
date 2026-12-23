use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::settings::catalog;
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::downloads::Status;
use ehviewer_storage::downloads::{self, Download, DownloadInfo};
use ehviewer_storage::library::Gallery;

use super::super::tests::{FACTS, PATIENCE, ready, signed_in, started, until};
use super::super::{DrawerDestination, EntrySearch, Phase};
use super::{
    DownloadsBody, DownloadsButton, DownloadsDialog, DownloadsFabAction, DownloadsGroupKind,
    DownloadsProgress, DownloadsScreen, convert,
};
use crate::ffi::launch;
use crate::services::testing::{Reply, closed_origin, routes};
use crate::services::{Desktop, Host, Services};

fn download_row(gid: i64, state: i32, legacy: i32, label: Option<&str>) -> DownloadInfo {
    DownloadInfo {
        gallery: Gallery {
            gid,
            token: format!("tok{gid}"),
            title: Some(format!("Gallery {gid}")),
            title_jpn: None,
            thumb_key: Some(format!("t{gid}.jpg")),
            category: 2,
            posted: None,
            uploader: Some("uploader".to_owned()),
            rating: 4.5,
            simple_tags: None,
            pages: 10,
            simple_language: None,
            favorite_slot: -2,
        },
        dirname: Some(format!("{gid}-title")),
        artists: vec!["painter".to_owned()],
        download: Download {
            gid,
            state,
            legacy,
            time: 1_700_000_000_000 + gid,
            label: label.map(str::to_owned),
        },
    }
}

fn seed_downloads_services(server_origin: &str, root: &std::path::Path) -> Arc<Services> {
    let desktop = Desktop::new(root).with_routes(routes(server_origin));
    {
        let first = Services::start(&desktop).unwrap();
        first.wait_for_background();
        first.downloads.library().add_label(Some("Keep")).unwrap();
        first.downloads.library().add_label(Some("Extra")).unwrap();
        let history = first.search_history.as_ref().unwrap();
        history.record("Gallery 1").unwrap();
        history.record("OldQuery").unwrap();
        first
            .settings
            .change(|prefs| {
                prefs.set(
                    catalog::SHOW_READING_PROGRESS.key.to_owned(),
                    Value::Boolean(true),
                );
            })
            .unwrap();
        signed_in(&first);
    }
    let mut writer = ehviewer_storage::writer::open(
        &crate::services::Layout::of(desktop.environment()).database,
        ehviewer_database::schema::Database::Eh,
        &desktop.environment().database,
    )
    .unwrap();
    downloads::put_download_info_keeping_favorite(
        &mut writer,
        &download_row(1, 3, 0, Some("Keep")),
    )
    .unwrap();
    downloads::put_download_info_keeping_favorite(
        &mut writer,
        &download_row(2, 1, 0, Some("Keep")),
    )
    .unwrap();
    downloads::put_download_info_keeping_favorite(&mut writer, &download_row(3, 4, 2, None))
        .unwrap();
    downloads::put_download_info_keeping_favorite(
        &mut writer,
        &download_row(4, 0, 0, Some("Extra")),
    )
    .unwrap();
    downloads::put_download_info_keeping_favorite(&mut writer, &download_row(5, 4, 0, None))
        .unwrap();
    downloads::put_download_info_keeping_favorite(&mut writer, &download_row(6, 5, 0, None))
        .unwrap();
    downloads::put_download_info_keeping_favorite(&mut writer, &download_row(7, 3, 0, None))
        .unwrap();
    drop(writer);

    let services = Arc::new(Services::start(&desktop).unwrap());
    services.wait_for_background();
    services
        .data
        .record_history(&ehviewer_domain::contracts::GalleryItemSummary {
            title: "Gallery 1".to_owned(),
            token: "tok1".to_owned(),
            thumbnail_key: "t1.jpg".to_owned(),
            category: 2,
            uploader: Some("uploader".to_owned()),
            page_count: 10,
            ..ehviewer_domain::contracts::GalleryItemSummary::sample(1)
        })
        .unwrap();
    services.data.put_read_page(1, 3).unwrap();
    services.data.put_read_page(2, 5).unwrap();
    services
}

#[test]
fn downloads_screen_covers_cards_labels_dialogs_filters_and_search() {
    let _ = DownloadState::Finished;
    let _ = closed_origin();
    let _ = Duration::ZERO;

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(crate::services::testing::Server::start(|_| {
        Reply::status(404, "")
    }));
    let root = tempfile::tempdir().unwrap();
    let services = seed_downloads_services(&server.origin(), root.path());
    let begun = Arc::clone(&services);
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, None));
    until(&shell, &notices, ready);
    shell.select(DrawerDestination::Downloads);
    let snap = until(&shell, &notices, |s| {
        s.stack
            .last()
            .is_some_and(|e| matches!(e.destination, super::super::Destination::Downloads))
    });
    let entry = snap.stack.last().unwrap().id;
    let screen = DownloadsScreen::open(&shell, entry);

    let first = loop {
        if let Some(s) = screen.snapshot(0)
            && s.body == DownloadsBody::Cards
        {
            break s;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    assert_eq!(first.cards.len(), 7);
    assert!(
        first
            .cards
            .iter()
            .any(|c| c.button == DownloadsButton::Done)
    );
    assert_eq!(first.cards[0].progress, DownloadsProgress::Idle);
    assert!(first.cards[0].badge_pages.is_some());
    // An unfinished download's badge has the reading progress; its line does
    // not.
    let unfinished = first.cards.iter().find(|card| card.gid == 2).unwrap();
    assert_eq!(unfinished.badge_pages.as_deref(), Some("6/10"));
    assert!(!unfinished.status.contains('/'));
    assert!(
        first
            .sheet
            .rows
            .iter()
            .any(|r| r.kind == DownloadsGroupKind::All)
    );
    assert!(
        first
            .sheet
            .rows
            .iter()
            .any(|r| r.kind == DownloadsGroupKind::Ungrouped)
    );
    assert!(
        first
            .sheet
            .rows
            .iter()
            .any(|r| r.kind == DownloadsGroupKind::Named)
    );

    // Toggle grid, selection, fab actions, start/stop, dialogs, filters, search, delete.
    exercise_downloads_selection_and_move(&screen, &services, &notices);
    exercise_downloads_dialogs_and_labels(&screen);
    let search = EntrySearch::open(&shell, entry);
    exercise_downloads_filters_search_and_delete(&screen, &search, &shell, &notices);
    let _ = Phase::Ready;
}

fn exercise_downloads_selection_and_move(
    screen: &DownloadsScreen,
    services: &Services,
    notices: &std::sync::mpsc::Receiver<super::super::tests::Notice>,
) {
    screen.toggle_grid();
    assert!(screen.snapshot(0).unwrap().layout.grid);
    screen.toggle_grid();
    screen.set_fab_hidden(true);
    screen.long_press(1);
    screen.tap(4);
    assert!(screen.snapshot(0).unwrap().selecting);
    screen.fab(DownloadsFabAction::SelectAll);
    screen.fab(DownloadsFabAction::Start);
    screen.fab(DownloadsFabAction::Stop);
    screen.long_press(1);
    screen.fab(DownloadsFabAction::Move);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::Move { .. })
    ));
    services.downloads.library().delete_label("Keep").unwrap();
    screen.move_to(1);
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.notice.is_some()
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    let _ = screen.snapshot(0);
    screen.dismiss_notice();
    services
        .downloads
        .library()
        .add_label(Some("Keep"))
        .unwrap();
    screen.long_press(4);
    screen.fab(DownloadsFabAction::Delete);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::Remove { .. })
    ));
    screen.confirm_remove(false);
    screen.set_fab_expanded(true);
    screen.set_fab_expanded(false);
    screen.start(3);
    screen.stop(3);
    screen.start_all();
    screen.stop_all();
    screen.start_all_reversed();
}

fn exercise_downloads_dialogs_and_labels(screen: &DownloadsScreen) {
    screen.fab(DownloadsFabAction::Sort);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::Sort { .. })
    ));
    screen.sort_picked(1, true);
    screen.fab(DownloadsFabAction::Filter);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::State { .. })
    ));
    screen.state_picked(0);
    screen.choose_grouping();
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::Grouping { .. })
    ));
    screen.grouping_picked(1);
    screen.choose_grouping();
    screen.grouping_picked(0);
    screen.choose_default_label();
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::DefaultLabel { .. })
    ));
    screen.default_label_picked(0);
    screen.reset_progress();
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::ResetProgress { .. })
    ));
    screen.confirm_reset();

    screen.new_label();
    screen.confirm_label("");
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::LabelName { error: Some(_), .. })
    ));
    screen.confirm_label("Keep");
    let _ = screen.snapshot(0);
    screen.confirm_label("Default");
    let _ = screen.snapshot(0);
    screen.confirm_label("Fresh");
    screen.rename_label("Fresh");
    let _ = screen.snapshot(0);
    screen.confirm_label("Renamed");
    screen.move_label(0, 1);
    screen.delete_label("Renamed");
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DownloadsDialog::DeleteLabel { .. })
    ));
    screen.confirm_delete_label();
}

fn exercise_downloads_filters_search_and_delete(
    screen: &DownloadsScreen,
    search: &EntrySearch,
    shell: &super::super::Shell,
    notices: &std::sync::mpsc::Receiver<super::super::tests::Notice>,
) {
    screen.show_ungrouped();
    let _ = screen.snapshot(0);
    screen.choose_grouping();
    screen.grouping_picked(1);
    screen.show_ungrouped();
    let _ = screen.snapshot(0);
    screen.choose_grouping();
    screen.grouping_picked(0);
    screen.show_group("Keep");
    screen.show_all();
    search.set_expanded(true);
    search.set_text("O");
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
        Some(DownloadsDialog::DeleteSearch { .. })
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
    search.set_text("Gallery");
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.bar
                .suggestions
                .iter()
                .any(|row| row.keyword == "Gallery 1")
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    search.tap_suggestion(0);
    search.submit("");
    search.open_image_search();
    assert!(shell.back());
    screen.fab(DownloadsFabAction::Shuffle);
    if shell.snapshot().stack.len() > 2 {
        assert!(shell.back());
    }
    screen.open_detail(1);
    if shell.snapshot().stack.len() > 2 {
        assert!(shell.back());
    }
    screen.tap(1);
    if shell.snapshot().stack.len() > 2 {
        assert!(shell.back());
    }
    screen.dismiss_dialog();
    screen.dismiss_notice();
    // Delete all downloads to cover empty body snapshot.
    screen.long_press(1);
    screen.fab(DownloadsFabAction::SelectAll);
    screen.fab(DownloadsFabAction::Delete);
    screen.confirm_remove(true);
    let _ = loop {
        if let Some(s) = screen.snapshot(0)
            && matches!(s.body, DownloadsBody::Empty { .. })
        {
            break s;
        }
        if notices.recv_timeout(Duration::from_secs(2)).is_err() {
            break screen.snapshot(0).unwrap();
        }
    };
}

#[test]
fn the_speed_of_a_card_takes_the_decimal_separator_of_the_language() {
    let running = Status::Transferring {
        finished: 1,
        total: 2,
        speed: 1_572_864,
    };
    let (_, progress) = convert::status(Catalog::new(Locale::De), &running, None);
    assert!(matches!(
        progress,
        DownloadsProgress::Running { speed, .. } if speed == "1,5 MiB/S"
    ));
}
