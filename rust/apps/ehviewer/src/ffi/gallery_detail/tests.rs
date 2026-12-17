use std::sync::Arc;
use std::time::Duration;

use ehviewer_screens::navigator::{SavedEntry, SavedStack, Target};

use super::super::Destination;
use super::super::gallery_list::tests::{Listener, Rig, page_ok, rig_site};
use super::super::images::{ImageFailure, PreviewClip, PreviewKey};
use super::super::tests::{ready, until};
use super::{
    DetailBody, DetailDialog, DetailSnapshot, DetailState, GalleryDetailScreen, InfoAction,
    TagAction,
};
use crate::services::testing::Reply;

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");

fn stack() -> SavedStack {
    SavedStack {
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
            destination,
            saved: None,
        })
        .collect(),
    }
}

/// A shell on the detail of gallery 42 whose site answers its page with `page`.
pub(in crate::ffi) fn rig(
    page: impl Fn() -> Reply + Send + Sync + 'static,
) -> (Rig, Arc<GalleryDetailScreen>) {
    let rig = rig_site(Some(stack()), move |target| {
        if target.starts_with("/g/") {
            page()
        } else {
            page_ok()
        }
    });
    let entry = until(&rig.shell, &rig.notices, ready)
        .stack
        .last()
        .unwrap()
        .id;
    let screen = rig.shell.gallery_detail(entry);
    (rig, screen)
}

fn shown(
    rig: &Rig,
    screen: &GalleryDetailScreen,
    done: impl Fn(&DetailSnapshot) -> bool,
) -> DetailSnapshot {
    loop {
        if let Some(snapshot) = screen.snapshot()
            && done(&snapshot)
        {
            return snapshot;
        }
        rig.notices.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}

pub(in crate::ffi) fn loaded(rig: &Rig, screen: &GalleryDetailScreen) -> DetailSnapshot {
    shown(rig, screen, |snapshot| {
        matches!(
            &snapshot.body,
            DetailBody::Content { content } if matches!(content.state, DetailState::Loaded { .. })
        )
    })
}

fn page_of(snapshot: &DetailSnapshot) -> &super::DetailPage {
    match &snapshot.body {
        DetailBody::Content {
            content:
                super::DetailContent {
                    state: DetailState::Loaded { page },
                    ..
                },
        } => page,
        other => panic!("no page: {other:?}"),
    }
}

#[test]
fn the_page_shows_display_ready_texts() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    let snapshot = loaded(&rig, &screen);
    assert_eq!(snapshot.title, "Title & More");
    assert_eq!(snapshot.labels.add_tag, "Add tag");
    assert_eq!(snapshot.labels.share, "Share");
    let DetailBody::Content { content } = &snapshot.body else {
        panic!("no content");
    };
    assert_eq!(content.gid, 42);
    assert_eq!(content.category.label, "MANGA");
    assert_eq!(content.uploader, "Alice & Bob");
    assert_eq!(content.read_text, "Read");
    assert_eq!(content.download_text, "Download");
    let info = content.info.as_ref().unwrap();
    assert_eq!(info.pages, "12 pages");
    assert_eq!(info.favored, "\u{2665} 3");
    let page = page_of(&snapshot);
    assert!(page.favorited);
    assert_eq!(page.favorite_text, "Read & Later");
    assert_eq!(page.torrent_text, "Torrent (3)");
    assert_eq!(page.rating_text, "AMAZING (4.50, 10)");
    assert_eq!(page.newer_versions.len(), 1);
    assert_eq!(page.tags.len(), 2);
    assert_eq!(page.previews.len(), 12);
    assert_eq!(
        page.previews[1].image.as_ref().unwrap().clip,
        Some(PreviewClip {
            x: 16,
            width: 80,
            height: 120
        })
    );
    assert!(page.previews[2].image.is_none());
    let comments = page.comments.as_ref().unwrap();
    assert_eq!(comments.comments.len(), 1);
    assert_eq!(comments.footer, "No more comments");
    assert_eq!(snapshot.notice.as_deref(), Some("Event & reward"));
    screen.dismiss_notice();
    assert_eq!(screen.snapshot().unwrap().notice, None);
}

#[test]
fn a_page_the_site_refuses_shows_the_failure_and_a_tap_asks_again() {
    let (rig, screen) = rig(|| Reply::status(500, ""));
    let snapshot = shown(&rig, &screen, |snapshot| {
        matches!(snapshot.body, DetailBody::Failed { .. })
    });
    let DetailBody::Failed { message } = snapshot.body else {
        unreachable!();
    };
    assert!(!message.is_empty());
    assert_eq!(snapshot.title, "");
    let before = rig.server.targets().len();
    screen.retry();
    while rig.server.targets().len() == before {
        rig.notices.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}

#[test]
fn the_information_sheet_lists_the_facts() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.info();
    let snapshot = screen.snapshot().unwrap();
    let Some(DetailDialog::Info { title, rows }) = snapshot.dialog else {
        panic!("no sheet");
    };
    assert_eq!(title, "Gallery Info");
    assert_eq!(rows.len(), 21);
    assert_eq!(rows[0].key, "GID");
    assert_eq!(rows[0].value, "42");
    assert_eq!(rows[2].action, InfoAction::CopyLink);
    assert_eq!(rows[9].action, InfoAction::Open);
    screen.copy_link(&rows[2].value);
    screen.copy(&rows[0].value);
    screen.dismiss_dialog();
    assert_eq!(screen.snapshot().unwrap().dialog, None);
}

#[test]
fn the_tag_menu_follows_the_votes_and_the_translation() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    let voted = screen.tag_menu("artist:Alice & Bob");
    let actions: Vec<_> = voted.iter().map(|row| row.action).collect();
    assert!(actions.starts_with(&[TagAction::Search, TagAction::Copy]));
    assert!(actions.contains(&TagAction::Definition));
    assert!(actions.contains(&TagAction::Filter));
    assert!(!actions.contains(&TagAction::CopyTranslation));
    assert_eq!(voted[0].label, "Search artist:Alice & Bob");
    assert!(screen.tag_menu("nothing").len() >= 4);

    screen.pick_tag_action("artist:x", TagAction::Copy);
    screen.pick_tag_action("artist:x", TagAction::CopyTranslation);
    screen.pick_tag_action("artist:x", TagAction::Filter);
    let asked = screen.snapshot().unwrap().dialog;
    assert!(matches!(asked, Some(DetailDialog::ConfirmBlock { .. })));
    screen.dismiss_dialog();
    for action in [
        TagAction::Search,
        TagAction::Definition,
        TagAction::VoteUp,
        TagAction::VoteDown,
        TagAction::Withdraw,
    ] {
        screen.pick_tag_action("artist:Alice & Bob", action);
    }
}

#[test]
fn the_dialogs_the_body_asks_for_are_records() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.add_tag();
    let asked = screen.snapshot().unwrap();
    assert!(
        matches!(&asked.dialog, Some(DetailDialog::AddTags { title, .. }) if title == "Add tag")
            || asked.notice.is_some()
    );
    screen.dismiss_dialog();
    screen.tags_chosen(Vec::new());

    screen.clear_cache();
    let Some(DetailDialog::ConfirmClearCache { confirm_text, .. }) =
        screen.snapshot().unwrap().dialog
    else {
        panic!("no question");
    };
    assert_eq!(confirm_text, "Clear all");
    screen.dismiss_dialog();

    screen.block_uploader();
    assert!(matches!(
        screen.snapshot().unwrap().dialog,
        Some(DetailDialog::ConfirmBlock { .. })
    ));
    screen.confirm();

    screen.rate();
    let rated = screen.snapshot().unwrap();
    match rated.dialog {
        Some(DetailDialog::Rating { texts, .. }) => {
            assert_eq!(texts.len(), 11);
            screen.rating_chosen(3.5);
        }
        None => assert!(rated.notice.is_some()),
        other => panic!("{other:?}"),
    }

    screen.favorite();
    screen.download();
    screen.share();
    screen.open_browser();
    screen.export_archive();
    screen.refresh();
    screen.read();
    screen.read_from_answered(false);
    screen.newer_version(0);
    screen.comment_link("https://example.org/");
}

#[test]
fn the_torrents_and_archives_ask_the_site() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.torrents();
    screen.archives();
    shown(&rig, &screen, |snapshot| {
        snapshot.notice.is_some() || snapshot.dialog.is_some()
    });
    screen.pick_torrent(0);
    screen.pick_archive(0);
}

#[test]
fn a_tap_on_the_comments_opens_them() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.comments();
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 3);
    assert_eq!(
        after.stack[2].destination,
        Destination::GalleryComments { gid: 42 }
    );
    let comments = rig.shell.comments(after.stack[2].id);
    let snapshot = comments.snapshot().unwrap();
    assert_eq!(snapshot.comments.len(), 1);
    assert_eq!(snapshot.comments[0].user, "Alice & Bob");
}

#[test]
fn a_previewed_comment_leaves_its_score_and_edit_time_to_the_comments() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    let snapshot = loaded(&rig, &screen);
    let preview = &page_of(&snapshot).comments.as_ref().unwrap().comments[0];
    assert_eq!(preview.user, "Alice & Bob");
    assert_eq!(preview.score, "");
    assert_eq!(preview.edited, "");
    screen.comments();
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 3);
    let comments = rig.shell.comments(after.stack[2].id).snapshot().unwrap();
    assert_eq!(comments.comments[0].score, "-7");
    assert!(!comments.comments[0].edited.is_empty());
}

#[test]
fn a_preview_opens_the_reader_and_the_tags_the_list() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.open_preview(3);
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 3);
    assert!(matches!(
        after.stack[2].destination,
        Destination::Reader {
            gid: 42,
            page: 3,
            ..
        }
    ));
    screen.tag_tapped("artist:x");
    screen.similar();
    screen.category();
    screen.uploader();
    screen.preview_shown(5);
    screen.retry_previews();
    assert!(!screen.prefetch(0).is_empty());
    assert!(screen.prefetch(u32::MAX).is_empty());
}

#[test]
fn a_handle_of_another_entry_has_no_snapshot() {
    let (rig, _) = rig(|| Reply::ok(DETAIL));
    let other = rig.shell.gallery_detail(9_999);
    assert!(other.snapshot().is_none());
    assert!(other.prefetch(0).is_empty());
    assert!(other.tag_menu("a:b").is_empty());
    other.pick_tag_action("a:b", TagAction::CopyTranslation);
    other.copy("text");
}

fn preview(clip: Option<PreviewClip>) -> PreviewKey {
    PreviewKey {
        url: "https://ehgt.org/preview.png".to_owned(),
        clip,
    }
}

#[test]
fn previews_load_as_pixels_whole_or_clipped() {
    let (rig, _screen) = rig(|| Reply::ok(DETAIL));
    let images = rig.shell.images();
    for clip in [
        None,
        Some(PreviewClip {
            x: 0,
            width: 10,
            height: 12,
        }),
    ] {
        let (sender, receiver) = std::sync::mpsc::channel();
        let _ticket = images.request_preview(preview(clip), Box::new(Listener(sender)));
        let image = receiver
            .recv_timeout(Duration::from_secs(20))
            .unwrap()
            .unwrap();
        // The sprite arrives whole; the clip is the UI's to cut.
        assert_eq!((image.width, image.height), (32, 48));
    }
    images.prefetch_previews(vec![preview(None)]);
}

#[test]
fn a_preview_the_site_refuses_fails() {
    let rig = rig_site(Some(stack()), |_| Reply::status(404, ""));
    until(&rig.shell, &rig.notices, ready);
    let (sender, receiver) = std::sync::mpsc::channel();
    let _ticket = rig
        .shell
        .images()
        .request_preview(preview(None), Box::new(Listener(sender)));
    let failure = receiver.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(matches!(failure, Err(ImageFailure::Failed { .. })));
}
