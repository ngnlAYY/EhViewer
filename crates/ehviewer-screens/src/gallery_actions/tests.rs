use std::sync::Arc;

use ehviewer_domain::download::DownloadState;

use super::{Choice, GalleryActions, Notice, Sheet};
use crate::env::{Details as _, Download, Failure, Fetched};
use crate::gallery_detail::open_reader;
use crate::navigator::{Command, Context, EntryId};
use crate::testing::{DownloadCall as Call, Host, detail_page, gallery, settle};
use crate::view::Changes;

pub(super) fn actions(host: &Arc<Host>) -> GalleryActions {
    GalleryActions::new(&Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    })
}

pub(super) async fn pumped(actions: &mut GalleryActions) -> Vec<Command> {
    settle().await;
    actions.pump()
}

pub(super) fn downloaded(host: &Host, state: DownloadState) {
    *host.details.download.lock().unwrap() = Some(Download {
        state,
        dirname: None,
    });
}

fn offered(actions: &GalleryActions) -> Vec<Choice> {
    match actions.view().sheet {
        Some(Sheet::Actions { actions, .. }) => actions,
        other => panic!("the menu is not open: {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn the_menu_offers_download_and_favorite_for_a_new_gallery() {
    let host = Host::new();
    let mut actions = actions(&host);
    assert_eq!(actions.view().sheet, None);
    actions.open(gallery(1));
    assert_eq!(
        actions.view().sheet,
        Some(Sheet::Actions {
            title: "gallery 1".to_owned(),
            actions: vec![Choice::Read, Choice::Download, Choice::Favorite],
        })
    );
}

#[tokio::test(start_paused = true)]
async fn the_menu_offers_delete_unfavorite_and_move_for_a_downloaded_favorite() {
    let host = Host::new();
    downloaded(&host, DownloadState::Finished);
    let mut actions = actions(&host);
    let mut favorite = gallery(1);
    favorite.favorite_slot = 3;
    actions.open(favorite);
    assert_eq!(
        offered(&actions),
        [
            Choice::Read,
            Choice::DeleteDownload,
            Choice::Unfavorite,
            Choice::Move
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn an_invalid_download_does_not_count_as_downloaded() {
    let host = Host::new();
    downloaded(&host, DownloadState::Invalid);
    let mut actions = actions(&host);
    actions.open(gallery(1));
    assert_eq!(
        offered(&actions),
        [Choice::Read, Choice::Download, Choice::Favorite]
    );
}

#[tokio::test(start_paused = true)]
async fn the_title_follows_the_japanese_title_setting() {
    let host = Host::new();
    let mut actions = actions(&host);
    let mut japanese = gallery(1);
    japanese.title_japanese = Some("nihongo".to_owned());
    actions.open(japanese.clone());
    assert!(matches!(
        actions.view().sheet,
        Some(Sheet::Actions { title, .. }) if title == "gallery 1"
    ));
    host.downloads
        .configure(|options| options.japanese_title = true);
    actions.open(japanese);
    assert!(matches!(
        actions.view().sheet,
        Some(Sheet::Actions { title, .. }) if title == "nihongo"
    ));
}

#[tokio::test(start_paused = true)]
async fn an_action_that_was_not_offered_is_ignored_and_dismissing_closes_the_menu() {
    let host = Host::new();
    let mut actions = actions(&host);
    actions.pick(Choice::Read);
    actions.open(gallery(1));
    actions.pick(Choice::Move);
    assert!(actions.view().sheet.is_some());
    actions.dismiss();
    assert_eq!(actions.view().sheet, None);
    assert!(actions.pump().is_empty());
}

#[tokio::test(start_paused = true)]
async fn reading_records_the_visit_and_opens_the_reader() {
    let host = Host::new();
    host.details.cache(detail_page(1, Vec::new(), 0));
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Read);
    assert_eq!(actions.view().sheet, None);
    assert_eq!(*host.details.history.lock().unwrap(), [1]);
    assert_eq!(actions.pump(), [open_reader(&gallery(1), -1)]);
}

#[tokio::test(start_paused = true)]
async fn reading_a_gallery_that_is_not_cached_reads_its_page_first() {
    let host = Host::new();
    let page = host.details.fetches.expect();
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Read);
    assert!(actions.pump().is_empty());
    page.send(Ok(Fetched {
        page: detail_page(1, Vec::new(), 0),
        notice: None,
    }))
    .unwrap();
    assert_eq!(pumped(&mut actions).await, [open_reader(&gallery(1), -1)]);
    assert!(host.details.cached(1).is_some());
}

#[tokio::test(start_paused = true)]
async fn a_page_that_cannot_be_read_says_so_and_a_notice_is_forgotten() {
    let host = Host::new();
    let page = host.details.fetches.expect();
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Read);
    page.send(Err(Failure::new("offline"))).unwrap();
    assert!(pumped(&mut actions).await.is_empty());
    assert_eq!(
        actions.view().notice,
        Some(Notice::Failed(Failure::new("offline")))
    );
    actions.dismiss_notice();
    assert_eq!(actions.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn deleting_a_download_asks_and_remembers_the_files_box() {
    let host = Host::new();
    downloaded(&host, DownloadState::Finished);
    let removed = host.details.removes.expect();
    let mut actions = actions(&host);
    actions.confirm_remove(true);
    actions.open(gallery(1));
    actions.pick(Choice::DeleteDownload);
    assert_eq!(
        actions.view().sheet,
        Some(Sheet::ConfirmRemove {
            title: "gallery 1".to_owned(),
            remove_files: false
        })
    );
    actions.confirm_remove(true);
    removed.send(Ok(())).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(*host.details.removed.lock().unwrap(), [(1, true)]);
    assert!(*host.details.remove_files.lock().unwrap());
    assert_eq!(actions.view().notice, None);

    let failed = host.details.removes.expect();
    actions.open(gallery(1));
    actions.pick(Choice::DeleteDownload);
    assert!(matches!(
        actions.view().sheet,
        Some(Sheet::ConfirmRemove {
            remove_files: true,
            ..
        })
    ));
    actions.confirm_remove(false);
    failed.send(Err(Failure::new("busy"))).unwrap();
    pumped(&mut actions).await;
    assert_eq!(
        actions.view().notice,
        Some(Notice::Failed(Failure::new("busy")))
    );
}

#[tokio::test(start_paused = true)]
async fn moving_a_download_picks_a_label() {
    let host = Host::new();
    downloaded(&host, DownloadState::Finished);
    host.downloads.set_labels(&["a", "b"]);
    let mut actions = actions(&host);
    actions.pick_move_label(1);
    actions.open(gallery(1));
    actions.pick(Choice::Move);
    assert_eq!(
        actions.view().sheet,
        Some(Sheet::MoveLabel {
            labels: vec!["a".to_owned(), "b".to_owned()]
        })
    );
    actions.pick_move_label(3);
    assert!(actions.view().sheet.is_some());
    actions.pick_move_label(2);
    assert_eq!(actions.view().sheet, None);
    actions.open(gallery(1));
    actions.pick(Choice::Move);
    actions.pick_move_label(0);
    assert_eq!(
        host.downloads.calls(),
        [
            Call::ChangeLabel(vec![1], Some("b".to_owned())),
            Call::ChangeLabel(vec![1], None)
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_download_that_left_the_list_is_not_moved_and_a_failed_move_says_so() {
    let host = Host::new();
    downloaded(&host, DownloadState::Finished);
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Move);
    *host.details.download.lock().unwrap() = None;
    actions.pick_move_label(0);
    assert!(host.downloads.calls().is_empty());

    downloaded(&host, DownloadState::Finished);
    *host.downloads.failure.lock().unwrap() = Some(Failure::new("no label"));
    actions.open(gallery(1));
    actions.pick(Choice::Move);
    actions.pick_move_label(0);
    assert_eq!(
        actions.view().notice,
        Some(Notice::Failed(Failure::new("no label")))
    );
}

#[tokio::test(start_paused = true)]
async fn nothing_happens_for_a_gallery_that_was_never_opened() {
    let host = Host::new();
    let mut actions = actions(&host);
    actions.open_reader();
    actions.push_reader();
    actions.sort_entries();
    actions.start(None);
    actions.add_favorite();
    actions.change_favorite(-2, "", true);
    actions.ask_slot(false);
    actions.ask_remove();
    actions.sheet = Some(Sheet::ConfirmRemove {
        title: String::new(),
        remove_files: false,
    });
    actions.confirm_remove(true);
    actions.sheet = Some(Sheet::MoveLabel { labels: Vec::new() });
    actions.pick_move_label(0);
    actions.sheet = Some(Sheet::Actions {
        title: String::new(),
        actions: vec![Choice::Read],
    });
    actions.pick(Choice::Read);
    assert!(pumped(&mut actions).await.is_empty());
    assert!(host.downloads.calls().is_empty());
    assert!(host.details.history.lock().unwrap().is_empty());
    assert!(host.details.changed.lock().unwrap().is_empty());
    assert_eq!(actions.view().notice, None);
}
