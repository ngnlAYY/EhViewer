//! Starting, stopping and deleting downloads.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::Event;
use ehviewer_spider::Fatal;
use ehviewer_testing::site::{
    GID, OTHER, Site, api_markup, image_bytes, page_markup, preview_html,
};
use ehviewer_testing::{Reply, until};
use tokio::sync::Notify;

use crate::rig::{Rig, ended, gallery, story};

/// A site whose images of gallery `stalled` never arrive.
fn stalled(pages: usize, stalled: i64) -> Site {
    let mut site = Site::new(pages);
    site.image = Arc::new(move |index, request| {
        if request.path().contains(&format!("/img/{stalled}/")) {
            Reply::ok(image_bytes(index)).stalling_after(0)
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    site
}

async fn running(rig: &Rig, gallery_id: i64) {
    let wait = async {
        while rig.library.state(gallery_id) != DownloadState::Downloading {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), wait)
        .await
        .expect("running");
}

#[tokio::test]
async fn a_download_runs_to_completion_and_is_recorded() {
    let rig = Rig::new(&Site::new(3)).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("start");
    assert_eq!(
        story(&mut events, GID).await.first().map(String::as_str),
        Some("started:42")
    );
    rig.idle().await;
    let item = rig.library.item(GID).expect("item");
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!((item.finished, item.downloaded, item.total), (3, 3, 3));
    let rows = rig.stored();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].download.state, 3);
    assert!(rig.dir(GID).join("00000001.jpg").exists());
    assert!(rig.dir(GID).join("ComicInfo.xml").exists());
}

#[tokio::test]
async fn starting_records_history_and_marks_the_download() {
    let rig = Rig::new(&stalled(3, GID)).await;
    rig.manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("start");
    let database = crate::rig::database(&rig.temp.path().join("eh.db"));
    let history = ehviewer_storage::library::history(&database).expect("history");
    assert_eq!(history.iter().map(|row| row.gid).collect::<Vec<_>>(), [GID]);
    assert_eq!(
        rig.library.has_downloads(&[GID, OTHER]),
        HashSet::from([GID])
    );
    rig.manager.stop_all().await.expect("stop");
    rig.idle().await;
}

#[tokio::test]
async fn updating_a_download_fetches_only_the_added_pages() {
    let total = Arc::new(AtomicUsize::new(2));
    let mut site = Site::new(2);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let old = std::fs::read(rig.dir(GID).join("00000001.jpg")).expect("old page");
    let images = |rig: &Rig| {
        rig.server
            .requests()
            .into_iter()
            .filter(|request| request.path().starts_with("/img/"))
            .map(|request| request.path().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(images(&rig).len(), 2);

    total.store(4, Ordering::SeqCst);
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("update");
    ended(&mut events, GID).await;
    rig.idle().await;
    let item = rig.library.item(GID).expect("item");
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!(
        (
            item.gallery.pages,
            item.finished,
            item.downloaded,
            item.total
        ),
        (4, 4, 4, 4)
    );
    assert_eq!(
        std::fs::read(rig.dir(GID).join("00000001.jpg")).expect("old page"),
        old
    );
    for index in [2, 3] {
        assert_eq!(
            std::fs::read(rig.dir(GID).join(format!("{:08}.jpg", index + 1))).expect("new page"),
            image_bytes(index)
        );
    }
    let requested = images(&rig);
    assert_eq!(requested.len(), 4);
    assert_eq!(
        requested
            .iter()
            .filter(|path| path.ends_with("/0.jpg") || path.ends_with("/1.jpg"))
            .count(),
        2
    );
    assert_eq!(rig.stored()[0].gallery.pages, 4);
}

#[tokio::test]
async fn updating_a_download_after_pages_are_removed_drops_the_old_files() {
    let total = Arc::new(AtomicUsize::new(4));
    let mut site = Site::new(4);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let images = rig
        .server
        .requests()
        .into_iter()
        .filter(|request| request.path().starts_with("/img/"))
        .count();
    assert_eq!(images, 4);
    let old = std::fs::read(rig.dir(GID).join("00000001.jpg")).expect("old page");

    total.store(2, Ordering::SeqCst);
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("update");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!(
        (
            item.gallery.pages,
            item.finished,
            item.downloaded,
            item.total
        ),
        (2, 2, 2, 2)
    );
    rig.idle().await;
    assert_eq!(
        rig.server
            .requests()
            .into_iter()
            .filter(|request| request.path().starts_with("/img/"))
            .count(),
        images
    );
    assert_eq!(
        std::fs::read(rig.dir(GID).join("00000001.jpg")).expect("old page"),
        old
    );
    assert!(rig.dir(GID).join("00000002.jpg").exists());
    assert!(!rig.dir(GID).join("00000003.jpg").exists());
    assert!(!rig.dir(GID).join("00000004.jpg").exists());
    assert_eq!(rig.stored()[0].gallery.pages, 2);
    let comic = std::fs::read_to_string(rig.dir(GID).join("ComicInfo.xml")).expect("comic");
    assert!(comic.contains("<PageCount>2</PageCount>"), "{comic}");
}

#[tokio::test]
async fn downloads_run_one_at_a_time_in_order() {
    let mut site = Site::new(2);
    site.image =
        Arc::new(|index, _| Reply::ok(image_bytes(index)).after(Duration::from_millis(150)));
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("first");
    rig.manager
        .start_download(&gallery(OTHER, 2), None)
        .await
        .expect("second");
    assert_eq!(rig.library.state(GID), DownloadState::Downloading);
    assert_eq!(rig.library.state(OTHER), DownloadState::Waiting);
    ended(&mut events, GID).await;
    let second = ended(&mut events, OTHER).await;
    assert_eq!(second.state, DownloadState::Finished);
    rig.idle().await;
}

#[tokio::test]
async fn stopping_a_running_download_cancels_it_and_starts_the_next() {
    let rig = Rig::new(&stalled(2, GID)).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("first");
    rig.manager
        .start_download(&gallery(OTHER, 2), None)
        .await
        .expect("second");
    running(&rig, GID).await;
    rig.manager.stop_download(GID).await.expect("stop");
    until(&mut events, |event| {
        matches!(event, Event::Cancelled(item) if item.gid() == GID).then_some(())
    })
    .await;
    assert_eq!(rig.library.state(GID), DownloadState::None);
    ended(&mut events, OTHER).await;
    rig.idle().await;
}

#[tokio::test]
async fn stopping_all_clears_the_queue_and_start_all_resumes_it() {
    let rig = Rig::new(&stalled(2, GID)).await;
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("first");
    rig.manager
        .start_download(&gallery(OTHER, 2), None)
        .await
        .expect("second");
    running(&rig, GID).await;
    rig.manager.stop_all().await.expect("stop all");
    assert!(rig.manager.is_idle());
    assert_eq!(rig.library.state(GID), DownloadState::None);
    assert_eq!(rig.library.state(OTHER), DownloadState::None);
    rig.manager.stop_range(&[]).await.expect("nothing");
    rig.manager.start_range(&[GID, OTHER]).await.expect("range");
    running(&rig, GID).await;
    assert_eq!(rig.library.state(OTHER), DownloadState::Waiting);
    rig.manager
        .stop_range(&[OTHER])
        .await
        .expect("stop waiting");
    assert_eq!(rig.library.state(OTHER), DownloadState::None);
    rig.manager.start_all().await.expect("all");
    assert_eq!(rig.library.state(OTHER), DownloadState::Waiting);
    rig.manager.stop_all().await.expect("stop all");
}

#[tokio::test]
async fn deleting_removes_the_row_and_optionally_the_files() {
    let rig = Rig::new(&Site::new(2)).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("first");
    rig.manager
        .start_download(&gallery(OTHER, 2), None)
        .await
        .expect("second");
    ended(&mut events, OTHER).await;
    rig.idle().await;
    rig.manager
        .delete_download(GID, true)
        .await
        .expect("delete");
    assert!(!rig.library.contains(GID));
    assert!(!rig.dir(GID).exists());
    rig.manager
        .delete_range(&[OTHER])
        .await
        .expect("delete range");
    assert!(rig.dir(OTHER).exists());
    assert_eq!(rig.stored(), Vec::new());
    until(&mut events, |event| {
        matches!(event, Event::Removed(_)).then_some(())
    })
    .await;
}

#[tokio::test]
async fn files_of_a_removed_download_stay_when_it_is_in_the_list_again() {
    let rig = Rig::new(&Site::new(2)).await;
    let mut events = rig.library.subscribe();
    let summary = gallery(GID, 2);
    let start = || rig.manager.start_download(&summary, None);
    start().await.expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let removed = rig.library.item(GID).expect("item");
    rig.manager.delete_range(&[GID]).await.expect("remove");
    start().await.expect("start again");
    rig.idle().await;
    rig.manager.delete_files(&removed).await.expect("kept");
    assert!(rig.dir(GID).exists());

    rig.manager.delete_range(&[GID]).await.expect("remove");
    rig.manager.delete_files(&removed).await.expect("deleted");
    assert!(!rig.dir(GID).exists());
}

#[tokio::test]
async fn deleting_a_running_download_stops_it_first() {
    let rig = Rig::new(&stalled(2, GID)).await;
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    running(&rig, GID).await;
    rig.manager
        .delete_download(GID, true)
        .await
        .expect("delete");
    assert!(rig.manager.is_idle());
    assert!(!rig.library.contains(GID));
}

#[tokio::test]
async fn a_failed_page_fails_the_download_until_it_is_started_again() {
    let broken = Arc::new(AtomicBool::new(true));
    let mut site = Site::new(2);
    let flag = Arc::clone(&broken);
    site.image = Arc::new(move |index, _| {
        if index == 1 && flag.load(Ordering::SeqCst) {
            Reply::status(500, "")
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
    broken.store(false, Ordering::SeqCst);
    rig.manager.start_all().await.expect("retry");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    rig.idle().await;
}

#[tokio::test]
async fn a_gallery_without_pages_fails() {
    let mut site = Site::new(0);
    site.previews = Arc::new(|_, _| Reply::status(500, ""));
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 0), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn an_exhausted_quota_stops_every_download() {
    let mut site = Site::new(2);
    site.page = Arc::new(|index, _| Reply::ok(page_markup(index, "https://ehgt.org/g/509.gif")));
    site.api = Arc::new(|index, _| Reply::ok(api_markup(index, "https://ehgt.org/g/509.gif")));
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    let fatal = until(&mut events, |event| match event {
        Event::Fatal(fatal) => Some(fatal.clone()),
        _ => None,
    })
    .await;
    assert_eq!(fatal, Fatal::QuotaExceeded);
    let wait = async {
        while rig.library.state(GID) != DownloadState::None {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("stopped");
    rig.idle().await;
}

#[tokio::test]
async fn labels_move_downloads_between_lists() {
    let rig = Rig::new(&Site::new(1)).await;
    rig.library.add_label(Some("Keep")).expect("label");
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), Some("Keep"))
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    assert_eq!(
        rig.library.item(GID).expect("item").label.as_deref(),
        Some("Keep")
    );
    assert_eq!(rig.stored()[0].download.label.as_deref(), Some("Keep"));
}

#[test]
fn start_download_on_shut_down_runtime_reports_blocking_interrupted() {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Waker};

    let setup_rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let rig = setup_rt.block_on(Rig::new(&Site::new(1)));

    let dead_rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let handle = dead_rt.handle().clone();
    dead_rt.shutdown_background();

    let _guard = handle.enter();
    let item = gallery(GID, 1);
    let fut = rig.manager.start_download(&item, None);
    let mut pinned = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    let result = pinned.as_mut().poll(&mut cx);
    assert!(matches!(result, std::task::Poll::Ready(Err(_))));
}

#[tokio::test]
async fn finishing_a_download_while_a_reader_holds_the_gallery_keeps_the_queen() {
    let rig = Rig::new(&Site::new(1)).await;
    let reader = rig
        .registry
        .obtain(
            ehviewer_spider::Gallery {
                summary: gallery(GID, 1),
                tag_groups: None,
            },
            ehviewer_spider::Mode::Read,
        )
        .expect("reader");
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    assert_eq!(rig.library.state(GID), DownloadState::Finished);
    assert!(
        rig.registry
            .release(&reader, ehviewer_spider::Mode::Read, false)
            .await
            .expect("release")
    );
}

#[tokio::test]
async fn releasing_a_stopped_download_tolerates_an_unusable_directory() {
    let rig = Rig::new(&stalled(2, GID)).await;
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    running(&rig, GID).await;
    let download_root = rig.temp.path().join("download");
    std::fs::remove_dir_all(&download_root).expect("remove dir");
    std::fs::write(&download_root, b"x").expect("write file");
    rig.manager.stop_all().await.expect("stop all");
    rig.idle().await;
    assert!(rig.manager.is_idle());
}

/// [`stalled`] whose metadata answers wait for the returned gate.
fn unanswered(pages: usize, gallery_id: i64) -> (Site, Arc<Notify>) {
    let mut site = stalled(pages, gallery_id);
    let gate = Arc::new(Notify::new());
    let held = Arc::clone(&gate);
    let metadata = Arc::clone(&site.metadata);
    site.metadata = Arc::new(move |request| metadata(request).gated(Arc::clone(&held)));
    (site, gate)
}

#[tokio::test]
async fn stopping_does_not_wait_for_the_metadata_of_the_stopped_download() {
    let (site, _gate) = unanswered(3, GID);
    let rig = Rig::new(&site).await;
    for gallery_id in [GID, OTHER] {
        rig.manager
            .start_download(&gallery(gallery_id, 3), None)
            .await
            .expect("start");
    }
    running(&rig, GID).await;
    tokio::time::timeout(Duration::from_secs(5), rig.manager.stop_download(GID))
        .await
        .expect("the stop returns")
        .expect("stop");
    assert_eq!(rig.library.state(GID), DownloadState::None);
    assert_ne!(rig.library.state(OTHER), DownloadState::Waiting);
}

#[tokio::test]
async fn a_download_started_again_runs_after_its_stop_has_ended() {
    let (mut site, gate) = unanswered(3, GID);
    let release = Arc::new(AtomicBool::new(false));
    let released = Arc::clone(&release);
    site.image = Arc::new(move |index, _| {
        if released.load(Ordering::SeqCst) {
            Reply::ok(image_bytes(index))
        } else {
            Reply::ok(image_bytes(index)).stalling_after(0)
        }
    });
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    let summary = gallery(GID, 3);
    rig.manager
        .start_download(&summary, None)
        .await
        .expect("start");
    rig.server.wait_under("/img/", 1).await;
    rig.manager.stop_download(GID).await.expect("stop");
    rig.manager
        .start_download(&summary, None)
        .await
        .expect("again");
    // A stop while the next run still waits leaves nothing to run.
    rig.manager.stop_download(GID).await.expect("stop again");
    assert!(rig.manager.is_idle());
    release.store(true, Ordering::SeqCst);
    rig.manager
        .start_download(&summary, None)
        .await
        .expect("resume");
    assert_eq!(rig.library.state(GID), DownloadState::Downloading);
    gate.notify_one();
    ended(&mut events, GID).await;
}

#[tokio::test]
async fn deleting_a_stopped_download_waits_for_its_stop() {
    let (site, gate) = unanswered(3, GID);
    let rig = Rig::new(&site).await;
    rig.manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("start");
    rig.server.wait_under("/img/", 1).await;
    rig.manager.stop_download(GID).await.expect("stop");
    let manager = Arc::clone(&rig.manager);
    let deleting = tokio::spawn(async move { manager.delete_download(GID, true).await });
    rig.server.wait_under("/api.php", 1).await;
    gate.notify_waiters();
    gate.notify_one();
    deleting.await.expect("task").expect("delete");
    assert!(!rig.library.contains(GID));
    assert!(!rig.dir(GID).exists());
}
