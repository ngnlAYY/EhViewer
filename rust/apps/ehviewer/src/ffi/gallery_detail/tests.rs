use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::gallery_versions::{VersionFact, VersionKey};
use ehviewer_effects::request::Request;
use ehviewer_engine::VersionSink;
use ehviewer_i18n::Locale;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::navigator::{SavedEntry, SavedStack, Target};

use super::super::Destination;
use super::super::comments::CommentsScreen;
use super::super::entry_actions::EntryActions;
use super::super::gallery_list::GalleryList;
use super::super::gallery_list::tests::{Listener, Rig, page_ok, rig_recording, rig_site};
use super::super::images::{ImageFailure, PreviewClip, PreviewKey};
use super::super::tests::{PATIENCE, ready, until};
use super::{
    DetailBody, DetailDialog, DetailSnapshot, DetailState, GalleryDetailScreen, InfoAction,
    TagAction, VersionRow,
};
use crate::services::testing::Reply;

const LIST: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_list.html");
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
            id: None,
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
    open(move |target| {
        if target.starts_with("/g/") {
            page()
        } else {
            page_ok()
        }
    })
}

/// A shell on the detail of gallery 42 whose site is `site`.
fn open(site: impl Fn(&str) -> Reply + Send + Sync + 'static) -> (Rig, Arc<GalleryDetailScreen>) {
    let rig = rig_site(Some(stack()), site);
    let entry = until(&rig.shell, &rig.notices, ready)
        .stack
        .last()
        .unwrap()
        .id;
    let screen = GalleryDetailScreen::open(&rig.shell, entry);
    (rig, screen)
}

fn shown(
    rig: &Rig,
    screen: &GalleryDetailScreen,
    done: impl Fn(&DetailSnapshot) -> bool,
) -> DetailSnapshot {
    loop {
        if let Some(snapshot) = screen.snapshot(0)
            && done(&snapshot)
        {
            return snapshot;
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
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
    assert_eq!(content.cover.gid, 42);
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
    // The page's event pane is a notification, not a message of the screen.
    assert_eq!(snapshot.notice, None);
}

#[test]
fn a_snapshot_carries_only_the_previews_that_changed() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    let first = loaded(&rig, &screen);
    let page = page_of(&first);
    assert_eq!(page.patch.at, None);
    assert_eq!(page.patch.total, 12);
    let again = screen.snapshot(page.patch.revision).unwrap();
    let again = page_of(&again);
    assert_eq!(again.patch.at, Some(Vec::new()));
    assert_eq!(again.previews, [] as [_; 0]);
    assert_eq!(again.tags, page.tags);
    assert_eq!(again.comments, page.comments);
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
    assert_ne!(message, "");
    assert_eq!(snapshot.title, "");
    let before = rig.server.targets().len();
    screen.retry();
    while rig.server.targets().len() == before {
        rig.notices.recv_timeout(PATIENCE).unwrap();
    }
}

#[test]
fn the_information_sheet_lists_the_facts() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.info();
    let snapshot = screen.snapshot(0).unwrap();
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
    assert_eq!(screen.snapshot(0).unwrap().dialog, None);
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
    let asked = screen.snapshot(0).unwrap().dialog;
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
    let asked = screen.snapshot(0).unwrap();
    assert!(
        matches!(&asked.dialog, Some(DetailDialog::AddTags { title, .. }) if title == "Add tag")
            || asked.notice.is_some()
    );
    screen.dismiss_dialog();
    screen.tags_chosen(Vec::new());

    screen.clear_cache();
    let Some(DetailDialog::ConfirmClearCache { confirm_text, .. }) =
        screen.snapshot(0).unwrap().dialog
    else {
        panic!("no question");
    };
    assert_eq!(confirm_text, "Clear all");
    screen.dismiss_dialog();

    screen.block_uploader();
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(DetailDialog::ConfirmBlock { .. })
    ));
    screen.confirm();

    screen.rate();
    let rated = screen.snapshot(0).unwrap();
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
fn a_message_leaves_once_it_was_shown() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    screen.rate();
    assert!(screen.snapshot(0).unwrap().notice.is_some());
    screen.dismiss_notice();
    assert_eq!(screen.snapshot(0).unwrap().notice, None);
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
fn the_snapshot_asks_to_wait_while_the_torrents_are_read() {
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let (rig, screen) = open(move |target| {
        if target.starts_with("/g/") {
            return Reply::ok(DETAIL);
        }
        if target.contains("torrent") {
            // Held until the test saw the wait, or dropped its end.
            let _ = held.lock().unwrap().recv();
        }
        page_ok()
    });
    assert_eq!(loaded(&rig, &screen).busy, None);
    screen.torrents();
    assert_eq!(
        screen.snapshot(0).unwrap().busy.as_deref(),
        Some("Please wait")
    );
    release.send(()).unwrap();
    drop(release);
    shown(&rig, &screen, |snapshot| snapshot.busy.is_none());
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
    let comments = CommentsScreen::open(&rig.shell, after.stack[2].id);
    let snapshot = comments.snapshot(0).unwrap();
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
    let comments = CommentsScreen::open(&rig.shell, after.stack[2].id)
        .snapshot(0)
        .unwrap();
    assert_eq!(comments.comments[0].score, "-7");
    assert_ne!(comments.comments[0].edited, "");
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
    screen.previews_in_view(3, 5);
    screen.preview_shown(5);
    screen.retry_previews();
    let _ = &screen;
    screen.rating_chosen(4.0);
    assert_ne!(screen.prefetch(0), [] as [_; 0]);
    assert_eq!(screen.prefetch(u32::MAX), [] as [_; 0]);
}

#[test]
fn a_handle_of_another_entry_has_no_snapshot() {
    let (rig, _) = rig(|| Reply::ok(DETAIL));
    let other = GalleryDetailScreen::open(&rig.shell, 9_999);
    assert!(other.snapshot(0).is_none());
    assert_eq!(other.prefetch(0), [] as [_; 0]);
    assert_eq!(other.tag_menu("a:b"), [] as [_; 0]);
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

#[test]
fn detail_loading_failed_and_read_progress_snapshots_render() {
    let (gate_tx, gate_rx) = std::sync::mpsc::channel::<()>();
    let gate_rx = std::sync::Mutex::new(Some(gate_rx));
    let rig = rig_site(Some(stack()), move |target| {
        if target.starts_with("/g/") {
            if let Some(rx) = gate_rx.lock().unwrap().take() {
                let _ = rx.recv_timeout(Duration::from_secs(5));
            }
            Reply::status(500, "")
        } else {
            page_ok()
        }
    });
    let snap = until(&rig.shell, &rig.notices, ready);
    let entry = snap.stack.last().unwrap().id;
    let screen = GalleryDetailScreen::open(&rig.shell, entry);
    let loading = screen.snapshot(0).unwrap();
    assert!(matches!(
        loading.body,
        super::DetailBody::Loading
            | super::DetailBody::Content {
                content: super::DetailContent {
                    state: super::DetailState::Loading,
                    ..
                }
            }
    ));
    screen.info();
    let _ = screen.snapshot(0);
    drop(gate_tx);
    let failed = shown(&rig, &screen, |s| {
        matches!(
            &s.body,
            super::DetailBody::Failed { .. }
                | super::DetailBody::Content {
                    content: super::DetailContent {
                        state: super::DetailState::Failed { .. },
                        ..
                    }
                }
        )
    });
    assert!(matches!(
        failed.body,
        super::DetailBody::Failed { .. } | super::DetailBody::Content { .. }
    ));
}

#[test]
fn detail_read_progress_and_preview_states_render() {
    let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hits_server = std::sync::Arc::clone(&hits);
    let (p_tx, p_rx) = std::sync::mpsc::channel::<()>();
    let p_rx = std::sync::Mutex::new(Some(p_rx));
    let rig_ok = rig_site(Some(stack()), move |target| {
        if target.starts_with("/g/") {
            if target.contains("?p=") {
                if let Some(rx) = p_rx.lock().unwrap().take() {
                    let _ = rx.recv_timeout(Duration::from_secs(5));
                }
                Reply::status(500, "")
            } else if hits_server.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0 {
                Reply::ok(DETAIL)
            } else {
                Reply::status(500, "")
            }
        } else {
            page_ok()
        }
    });
    let snap_ok = until(&rig_ok.shell, &rig_ok.notices, ready);
    let entry_ok = snap_ok.stack.last().unwrap().id;
    let screen_ok = GalleryDetailScreen::open(&rig_ok.shell, entry_ok);
    let _ = shown(&rig_ok, &screen_ok, |s| {
        matches!(
            &s.body,
            super::DetailBody::Content {
                content: super::DetailContent {
                    state: super::DetailState::Loaded { page: _ },
                    ..
                }
            }
        )
    });
    rig_ok.services.visits.wait();
    rig_ok.services.data.put_read_page(42, 2).unwrap();
    rig_ok.shell.resumed();
    let _ = screen_ok.snapshot(0);
    screen_ok.favorite();
    EntryActions::open(&rig_ok.shell, entry_ok).pick_favorite_slot(1, "");
    screen_ok.preview_shown(5);
    let _ = shown(&rig_ok, &screen_ok, |s| {
        matches!(
            &s.body,
            super::DetailBody::Content {
                content: super::DetailContent {
                    state: super::DetailState::Loaded { page },
                    ..
                }
            } if matches!(page.previews_state, super::PreviewState::Loading)
        )
    });
    drop(p_tx);
    let _ = shown(&rig_ok, &screen_ok, |s| {
        matches!(
            &s.body,
            super::DetailBody::Content {
                content: super::DetailContent {
                    state: super::DetailState::Loaded { page },
                    ..
                }
            } if matches!(page.previews_state, super::PreviewState::Failed { .. })
        )
    });
    screen_ok.refresh();
    let _ = screen_ok.snapshot(0);
}

#[test]
fn detail_unfavorited_no_comments_and_local_favorite_render() {
    let cdiv_start = DETAIL.find(r#"<div id="cdiv">"#).unwrap();
    let unfav_nocomments = format!(
        "{}<div id=\"cdiv\"><div id=\"chd\"></div></div>\n  </body>\n</html>\n",
        DETAIL[..cdiv_start].replace(
            r#"<div title="Read &amp; Later" style="background-position:0px -2px"></div>"#,
            "",
        )
    );
    let (rig_unfav, screen_unfav) = self::rig(move || Reply::ok(unfav_nocomments.clone()));
    let _ = shown(&rig_unfav, &screen_unfav, |s| {
        matches!(
            &s.body,
            super::DetailBody::Content {
                content: super::DetailContent {
                    state: super::DetailState::Loaded { .. },
                    ..
                }
            }
        )
    });
    screen_unfav.favorite();
    let entry_unfav = rig_unfav.shell.snapshot().stack.last().unwrap().id;
    EntryActions::open(&rig_unfav.shell, entry_unfav).pick_favorite_slot(0, "");
    let _ = shown(&rig_unfav, &screen_unfav, |s| {
        matches!(
            &s.body,
            super::DetailBody::Content {
                content: super::DetailContent {
                    state: super::DetailState::Loaded { page },
                    ..
                }
            } if page.favorite_text == "Local Favorites"
        )
    });
}

#[test]
fn a_signed_in_account_is_offered_the_votes_each_tag_allows() {
    let page = DETAIL.replace("var apiuid = -1;", "var apiuid = 5;");
    let (rig, screen) = rig(move || Reply::ok(page.clone()));
    loaded(&rig, &screen);
    let labels = |tag: &str| -> Vec<(TagAction, String)> {
        screen
            .tag_menu(tag)
            .into_iter()
            .filter(|row| {
                matches!(
                    row.action,
                    TagAction::VoteUp | TagAction::VoteDown | TagAction::Withdraw
                )
            })
            .map(|row| (row.action, row.label))
            .collect()
    };
    assert_eq!(
        labels("artist:Second Artist"),
        [
            (TagAction::VoteUp, "Vote up".to_owned()),
            (TagAction::VoteDown, "Vote down".to_owned()),
        ]
    );
    let withdraw = [(TagAction::Withdraw, "Withdraw vote".to_owned())];
    assert_eq!(labels("artist:Alice & Bob"), withdraw);
    assert_eq!(labels("language:english"), withdraw);

    // Where no vote stands there is nothing to withdraw.
    screen.pick_tag_action("artist:Second Artist", TagAction::Withdraw);
    // Withdrawing votes against the vote that stands.
    for (tag, value) in [("artist:Alice & Bob", -1), ("language:english", 1)] {
        screen.pick_tag_action(tag, TagAction::Withdraw);
        loop {
            let sent = rig.server.requests().into_iter().any(|request| {
                let body = request.body_text();
                body.contains("taggallery")
                    && body.contains(tag)
                    && body.contains(&format!("\"vote\":{value}"))
            });
            if sent {
                break;
            }
            rig.notices.recv_timeout(PATIENCE).unwrap();
        }
    }
    let unvoted = rig
        .server
        .requests()
        .into_iter()
        .any(|request| request.body_text().contains("Second Artist"));
    assert!(!unvoted);
}

const DICTIONARY: &str = r#"{"data":[{"namespace":"rows","data":{"artist":{"name":"Painter"}}},{"namespace":"artist","data":{"Alice & Bob":{"name":"Translated"}}}]}"#;

#[test]
fn a_loaded_dictionary_translates_the_tags_and_offers_to_copy_that() {
    let (rig, recorder) = rig_recording(Some(stack()), |target| {
        if target.starts_with("/g/") {
            Reply::ok(DETAIL)
        } else if target.ends_with("/sha") {
            Reply::ok("one")
        } else if target.ends_with("db.text.json") {
            Reply::ok(DICTIONARY)
        } else {
            page_ok()
        }
    });
    let entry = until(&rig.shell, &rig.notices, ready)
        .stack
        .last()
        .unwrap()
        .id;
    let screen = GalleryDetailScreen::open(&rig.shell, entry);
    loaded(&rig, &screen);
    rig.services
        .settings
        .change(|preferences| {
            preferences.set("show_tag_translations".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    let tags = &rig.services.tags;
    tags.follow_locale(Locale::ZhCn);
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(tags.refresh(&rig.services.engine));

    let artists = |page: &super::DetailPage| page.tags[0].clone();
    let snapshot = shown(&rig, &screen, |snapshot| {
        matches!(
            &snapshot.body,
            DetailBody::Content { content } if matches!(
                &content.state,
                DetailState::Loaded { page } if artists(page).namespace == "Painter"
            )
        )
    });
    let group = artists(page_of(&snapshot));
    assert_eq!(group.tags[0].text, "Translated");
    assert_eq!(group.tags[0].value, "artist:Alice & Bob");
    let menu = screen.tag_menu("artist:Alice & Bob");
    assert!(
        menu.iter()
            .any(|row| row.action == TagAction::CopyTranslation && row.label == "Copy translation")
    );
    screen.pick_tag_action("artist:Alice & Bob", TagAction::CopyTranslation);
    let copied = Request::CopyText {
        text: "Translated".to_owned(),
        sensitive: false,
    };
    while !recorder.requests().contains(&copied) {
        rig.notices.recv_timeout(PATIENCE).unwrap();
    }
}

#[test]
fn more_than_two_comments_are_announced() {
    let comment = r#"<div class="c1"><div class="c3">Posted on 02 August 2026, 13:45 by: <a>Bob</a></div><div class="c6" id="comment_ID">More</div></div>"#;
    let added: String = ["124", "125"].map(|id| comment.replace("ID", id)).concat();
    let page = DETAIL.replace(
        r#"<a id="loadmore">Load older comments</a></div>"#,
        &format!(r#"<a id="loadmore">Load older comments</a></div>{added}"#),
    );
    let (rig, screen) = rig(move || Reply::ok(page.clone()));
    let snapshot = loaded(&rig, &screen);
    let comments = page_of(&snapshot).comments.as_ref().unwrap();
    assert_eq!(comments.comments.len(), 2);
    assert_eq!(comments.footer, "More comments");
}

#[test]
fn a_newer_version_the_page_does_not_list_is_named_without_a_title() {
    let (rig, screen) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &screen);
    rig.services.versions.learned(&[VersionFact::Replaced {
        gallery_id: 42,
        newest: VersionKey {
            gallery_id: 99,
            token: "aa".to_owned(),
        },
    }]);
    screen.refresh();
    let snapshot = shown(&rig, &screen, |snapshot| {
        matches!(
            &snapshot.body,
            DetailBody::Content { content } if matches!(
                &content.state,
                DetailState::Loaded { page } if page.newer_versions.len() == 2
            )
        )
    });
    assert_eq!(
        page_of(&snapshot).newer_versions,
        [
            VersionRow {
                title: "New & Version".to_owned(),
                posted: "2026-08-03".to_owned(),
            },
            VersionRow {
                title: "Newest version".to_owned(),
                posted: String::new(),
            },
        ]
    );
}

#[test]
fn a_listed_gallery_whose_page_fails_keeps_its_summary_beside_the_failure() {
    let rig = rig_site(None, |target| {
        if target.starts_with("/g/") {
            Reply::status(500, "")
        } else if target.starts_with("/?") || target == "/" {
            Reply::ok(LIST.replace("ir irr", "ir"))
        } else {
            page_ok()
        }
    });
    let entry = until(&rig.shell, &rig.notices, ready)
        .stack
        .last()
        .unwrap()
        .id;
    let list = GalleryList::open(&rig.shell, entry);
    while list
        .snapshot(0)
        .is_none_or(|snapshot| snapshot.items.is_empty())
    {
        rig.notices.recv_timeout(PATIENCE).unwrap();
    }
    list.open_item(0);
    let stack = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 2);
    let screen = GalleryDetailScreen::open(&rig.shell, stack.stack[1].id);
    let snapshot = shown(&rig, &screen, |snapshot| {
        matches!(
            &snapshot.body,
            DetailBody::Content { content } if matches!(content.state, DetailState::Failed { .. })
        )
    });
    assert_ne!(snapshot.title, "");
    let DetailBody::Content { content } = snapshot.body else {
        unreachable!("matched above");
    };
    let DetailState::Failed { message } = content.state else {
        unreachable!("matched above");
    };
    assert_ne!(message, "");
}
