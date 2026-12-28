use std::sync::Arc;

use ehviewer_domain::gallery_versions::{FullReason, Reuse};
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_screens::env::Failure;
use ehviewer_screens::gallery_update::{State, View};
use ehviewer_screens::navigator::{SavedEntry, SavedStack, Target};

use super::super::gallery_detail::{DetailBody, DetailSnapshot, DetailState, GalleryDetailScreen};
use super::super::tests::{FACTS, PATIENCE, ready, started, until};
use super::super::{Destination, DownloadsPillKind, DownloadsScreen, DrawerDestination};
use super::{EntryUpdate, dialog, verdict};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, download, start_listing};

const LOCALES: [Locale; 4] = [Locale::Base, Locale::ZhCn, Locale::ZhTw, Locale::Ja];

const fn incremental(exact: bool) -> Reuse {
    Reuse::Incremental {
        shared: 7,
        pages: 10,
        exact,
    }
}

#[test]
fn a_verdict_gives_numbers_only_when_every_page_was_compared() {
    let base = Catalog::new(Locale::Base);
    assert_eq!(
        verdict(base, incremental(true)),
        "Pages of the newer version already downloaded: 7 of 10. Still to download: 3."
    );
    assert_eq!(
        verdict(
            base,
            Reuse::Full {
                pages: 12,
                reason: FullReason::NothingStored
            }
        ),
        "The earlier download has no stored pages; every page will be downloaded (12 in total)."
    );
    assert_eq!(
        verdict(Catalog::new(Locale::ZhCn), incremental(true)),
        "新版本的 10 页中有 7 页已下载，还需下载 3 页。"
    );
    for locale in LOCALES {
        let said = verdict(Catalog::new(locale), incremental(false));
        assert!(!said.is_empty() && !said.contains(|c: char| c.is_ascii_digit()));
        for reason in [
            FullReason::NothingStored,
            FullReason::NothingShared,
            FullReason::NoOriginal,
        ] {
            let full = Reuse::Full { pages: 12, reason };
            assert!(verdict(Catalog::new(locale), full).contains("12"));
        }
    }
}

#[test]
fn the_dialog_offers_the_update_once_the_newer_gallery_is_known() {
    let base = Catalog::new(Locale::Base);
    let shown = |state| {
        let snapshot = dialog(
            base,
            &View {
                state,
                delete: true,
            },
        );
        (
            snapshot.checking,
            snapshot.confirm_text,
            snapshot.delete_text.is_some(),
            snapshot.message,
        )
    };
    assert_eq!(
        shown(State::Checking),
        (
            true,
            None,
            false,
            "Checking which pages can be kept".to_owned()
        )
    );
    let (_, confirm, delete, _) = shown(State::Offered(Ok(incremental(true))));
    assert_eq!(
        (confirm.as_deref(), delete),
        (Some("Update incrementally"), true)
    );
    let full = Reuse::Full {
        pages: 3,
        reason: FullReason::NothingShared,
    };
    assert_eq!(
        shown(State::Offered(Ok(full))).1.as_deref(),
        Some("Download in full")
    );
    let (_, confirm, _, message) = shown(State::Offered(Err(Failure::new("offline"))));
    assert_eq!(confirm.as_deref(), Some("Update"));
    assert_eq!(message, "Could not check the pages: offline");
    assert_eq!(
        shown(State::Failed(Failure::new("gone"))),
        (false, None, false, "gone".to_owned())
    );
}

const FINISHED: i32 = 3;

/// The metadata API's answers about gallery 1, replaced by gallery 9, and
/// about gallery 9.
fn answer(body: &str) -> Reply {
    if body.contains("[9,") {
        Reply::ok(concat!(
            r#"{"gmetadata":[{"gid":9,"title":"gallery 9","title_jpn":"","#,
            r#""category":"Manga","thumb":"","uploader":"up","posted":"0","#,
            r#""filecount":"12","rating":"4","tags":[]}]}"#
        ))
    } else {
        Reply::ok(r#"{"gmetadata":[{"gid":1,"current_gid":"9","current_key":"aa"}]}"#)
    }
}

#[test]
fn the_pill_of_a_card_opens_the_dialog_which_judges_and_closes() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        if request.path() == "/api.php" {
            answer(&request.body_text())
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(start_listing(
        root.path(),
        &server.origin(),
        &[download(1, FINISHED)],
    ));
    let (shell, notices) = started(&[], move || launch::begin(&services, FACTS, None));
    until(&shell, &notices, ready);
    shell.select(DrawerDestination::Downloads);
    let stack = until(&shell, &notices, |snapshot| {
        snapshot
            .stack
            .last()
            .is_some_and(|entry| matches!(entry.destination, Destination::Downloads))
    });
    let entry = stack.stack.last().unwrap().id;
    let screen = DownloadsScreen::open(&shell, entry);
    let update = EntryUpdate::open(&shell, entry);
    let awaited = |read: &dyn Fn(&super::super::DownloadsSnapshot) -> bool| loop {
        if let Some(shown) = screen.snapshot(0).filter(|shown| read(shown)) {
            return shown;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    screen.check_versions();
    // The site of the test lists no pages, so the card stays unjudged.
    let shown = awaited(&|shown| {
        shown
            .cards
            .first()
            .is_some_and(|card| card.update.is_some())
    });
    let pill = shown.cards[0].update.as_ref().unwrap();
    assert_eq!(
        (pill.kind, pill.text.as_str()),
        (DownloadsPillKind::Available, "Update available")
    );
    assert_eq!(shown.update, None);
    assert!(shown.actions.is_some());

    screen.open_update(1);
    let shown = awaited(&|shown| shown.update.as_ref().is_some_and(|shown| !shown.checking));
    let dialog = shown.update.unwrap();
    assert_eq!(
        dialog.message,
        "The earlier download has no stored pages; every page will be downloaded (12 in total)."
    );
    assert_eq!(dialog.confirm_text.as_deref(), Some("Download in full"));
    assert!(!dialog.delete_earlier);
    update.set_delete(true);
    assert!(screen.snapshot(0).unwrap().update.unwrap().delete_earlier);
    update.dismiss();
    let shown = screen.snapshot(0).unwrap();
    assert_eq!(shown.update, None);
    // The card keeps what the dialog found.
    assert_eq!(
        shown.cards[0].update.as_ref().unwrap().kind,
        DownloadsPillKind::Full
    );
}

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");

#[test]
fn the_card_of_a_downloaded_detail_opens_the_dialog_and_confirming_follows_it() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        if request.target.starts_with("/g/42/") {
            Reply::ok(DETAIL)
        } else if request.path() == "/api.php" {
            Reply::ok(concat!(
                r#"{"gmetadata":[{"gid":43,"title":"gallery 43","title_jpn":"","#,
                r#""category":"Manga","thumb":"","uploader":"up","posted":"0","#,
                r#""filecount":"12","rating":"4","tags":[]}]}"#
            ))
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(start_listing(
        root.path(),
        &server.origin(),
        &[download(42, FINISHED)],
    ));
    let restored = SavedStack {
        version: 1,
        entries: [
            Target::HomePage,
            Target::GalleryDetail {
                gid: 42,
                token: "abcdef1234".to_owned(),
                page: 0,
            },
        ]
        .into_iter()
        .map(|destination| SavedEntry {
            id: None,
            destination,
            saved: None,
        })
        .collect(),
    };
    let begun = Arc::clone(&services);
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, Some(restored)));
    let stack = until(&shell, &notices, ready).stack;
    let (home, entry) = (stack[0].id, stack[1].id);
    let screen = GalleryDetailScreen::open(&shell, entry);
    // An entry without a dialog ignores the dialog's inputs.
    let none = EntryUpdate::open(&shell, home);
    none.set_delete(true);
    none.confirm();
    none.dismiss();
    let awaited = |read: &dyn Fn(&DetailSnapshot) -> bool| loop {
        if let Some(shown) = screen.snapshot(0).filter(|shown| read(shown)) {
            return shown;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    awaited(&|shown| {
        matches!(
            &shown.body,
            DetailBody::Content { content } if matches!(
                &content.state,
                DetailState::Loaded { page } if page.update.is_some()
            )
        )
    });
    screen.open_update();
    let shown = awaited(&|shown| shown.update.as_ref().is_some_and(|shown| !shown.checking));
    let dialog = shown.update.unwrap();
    assert!(dialog.confirm_text.is_some(), "{dialog:?}");

    EntryUpdate::open(&shell, entry).confirm();
    assert_eq!(screen.snapshot(0).unwrap().update, None);
    // The newer version is followed from the downloaded one.
    assert_eq!(services.versions.ancestors(43), [42]);
}
