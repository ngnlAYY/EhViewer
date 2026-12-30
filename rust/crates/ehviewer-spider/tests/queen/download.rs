//! Download mode: the directory, the metadata file, `ComicInfo.xml` and resuming.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_domain::contracts::{GalleryTag, GalleryTagGroup, GalleryTagPower, GalleryTagVote};
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_spider::event::PageState;
use ehviewer_spider::{Event, Gallery, Mode};
use ehviewer_testing::site::{GID, Site, image_bytes, preview_html, ptoken};
use ehviewer_testing::{Reply, until};

use tokio::sync::Notify;
use tokio::sync::mpsc::unbounded_channel;

use crate::rig::{Rig, finished, gallery, ready};

fn detailed() -> Gallery {
    let mut gallery = gallery(3);
    gallery.tag_groups = Some(vec![GalleryTagGroup {
        namespace: "artist".to_owned(),
        tags: vec![GalleryTag {
            text: "someone".to_owned(),
            power: GalleryTagPower::Solid,
            vote: GalleryTagVote::None,
        }],
    }]);
    gallery
}

#[tokio::test]
async fn a_download_fills_the_directory_and_leaves_its_metadata() {
    let rig = Rig::new(&Site::new(5)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(5), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    assert_eq!(finished(&mut events).await, (5, 5, false));
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    let directory = rig.directory();
    for index in 0..5 {
        let name = format!("{:08}.jpg", index + 1);
        assert_eq!(
            std::fs::read(directory.join(name)).unwrap(),
            image_bytes(index)
        );
    }
    let info = SpiderInfo::from_cbor(&std::fs::read(directory.join(".ehviewer")).unwrap()).unwrap();
    assert_eq!((info.gid, info.pages, info.preview_per_page), (GID, 5, 4));
    assert_eq!(info.p_token_map.get(&4), Some(&ptoken(4)));
    assert!(!directory.join("00000001.jpg.tmp").exists());
}

#[tokio::test]
async fn a_list_gallery_gets_its_metadata_refreshed_before_comic_info_is_written() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    let xml = std::fs::read_to_string(rig.directory().join("ComicInfo.xml")).unwrap();
    assert!(xml.contains("<Series>Filled</Series>"), "{xml}");
    assert!(xml.contains("<PageCount>3</PageCount>"), "{xml}");
    assert_eq!(queen.gallery().summary.title, "Filled");
    assert_eq!(refreshes(&rig), 1);
    assert_eq!(rig.downloads.artists(GID), Some(Vec::new()));
}

#[tokio::test]
async fn an_opened_gallery_writes_comic_info_from_its_tags_without_a_refresh() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(detailed(), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    let xml = std::fs::read_to_string(rig.directory().join("ComicInfo.xml")).unwrap();
    assert!(xml.contains("<Penciller>someone</Penciller>"), "{xml}");
    assert!(xml.contains("<Series>Title</Series>"), "{xml}");
    assert_eq!(refreshes(&rig), 0);
    assert_eq!(rig.downloads.artists(GID), Some(vec!["someone".to_owned()]));
}

#[tokio::test]
async fn a_failed_refresh_leaves_no_comic_info_but_the_metadata_is_kept() {
    let mut site = Site::new(3);
    site.metadata = Arc::new(|_| Reply::status(503, "<html>down</html>"));
    let rig = Rig::new(&site).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    assert!(!rig.directory().join("ComicInfo.xml").exists());
    assert!(rig.directory().join(".ehviewer").is_file());
}

#[tokio::test]
async fn an_archived_download_writes_neither_comic_info_nor_metadata() {
    let rig = Rig::new(&Site::new(3)).await;
    std::fs::create_dir_all(rig.directory()).unwrap();
    std::fs::write(rig.directory().join(format!("{GID}.cbz")), b"archive").unwrap();
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    registry
        .release(&queen, Mode::Download, true)
        .await
        .unwrap();
    assert!(!rig.directory().join("ComicInfo.xml").exists());
    assert!(!rig.directory().join(".ehviewer").exists());
    assert_eq!(refreshes(&rig), 0);
}

#[tokio::test]
async fn archives_enabled_without_an_archive_still_write_the_metadata() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    registry
        .release(&queen, Mode::Download, true)
        .await
        .unwrap();
    assert!(rig.directory().join("ComicInfo.xml").is_file());
    assert!(rig.directory().join(".ehviewer").is_file());
    assert_eq!(refreshes(&rig), 1);
}

#[tokio::test]
async fn a_download_resumes_from_its_files_and_metadata() {
    let rig = Rig::new(&Site::new(5)).await;
    let first = rig.registry();
    let queen = first.obtain(detailed_with(5), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    first.release(&queen, Mode::Download, false).await.unwrap();
    let (images, previews, pages) = (
        rig.server.under("/img/").len(),
        rig.server.under("/g/").len(),
        rig.server.under("/s/").len() + rig.server.under("/api.php").len(),
    );
    assert_eq!((images, previews), (5, 2));

    let second = rig.registry();
    let queen = second.obtain(detailed_with(5), Mode::Download).unwrap();
    assert_eq!(queen.await_ready().await.unwrap(), 5);
    let mut events = queen.subscribe();
    finished(&mut events).await;
    second.release(&queen, Mode::Download, false).await.unwrap();
    assert_eq!(rig.server.under("/img/").len(), images);
    assert_eq!(rig.server.under("/g/").len(), previews);
    assert_eq!(
        rig.server.under("/s/").len() + rig.server.under("/api.php").len(),
        pages
    );
}

fn detailed_with(pages: i32) -> Gallery {
    let mut gallery = detailed();
    gallery.summary.page_count = pages;
    gallery
}

#[tokio::test]
async fn a_gallery_that_gained_pages_downloads_only_the_new_ones() {
    let total = Arc::new(AtomicUsize::new(3));
    let mut site = Site::new(3);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    let rig = Rig::new(&site).await;
    let first = rig.registry();
    let queen = first.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    assert_eq!(finished(&mut events).await, (3, 3, false));
    first.release(&queen, Mode::Download, false).await.unwrap();
    let old: Vec<Vec<u8>> = (0..3)
        .map(|index| std::fs::read(rig.directory().join(format!("{:08}.jpg", index + 1))).unwrap())
        .collect();
    assert_eq!(rig.server.under("/img/").len(), 3);

    total.store(5, Ordering::SeqCst);
    let second = rig.registry();
    let queen = second.obtain(gallery(5), Mode::Download).unwrap();
    assert_eq!(queen.await_ready().await.unwrap(), 5);
    let mut events = queen.subscribe();
    assert_eq!(finished(&mut events).await, (5, 5, false));
    second.release(&queen, Mode::Download, false).await.unwrap();
    assert_eq!(rig.server.under("/img/").len(), 5);
    for (index, bytes) in old.iter().enumerate() {
        let name = format!("{:08}.jpg", index + 1);
        assert_eq!(
            std::fs::read(rig.directory().join(&name)).unwrap(),
            *bytes,
            "{name}"
        );
    }
    for index in 3..5 {
        let name = format!("{:08}.jpg", index + 1);
        assert_eq!(
            std::fs::read(rig.directory().join(&name)).unwrap(),
            image_bytes(index)
        );
    }
    let info =
        SpiderInfo::from_cbor(&std::fs::read(rig.directory().join(".ehviewer")).unwrap()).unwrap();
    assert_eq!((info.pages, info.preview_per_page), (5, 4));
}

#[tokio::test]
async fn a_gained_gallery_keeps_its_old_pages_when_the_previews_fail() {
    let total = Arc::new(AtomicUsize::new(2));
    let mut site = Site::new(2);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        let total = shown.load(Ordering::SeqCst);
        if total == 4 {
            Reply::status(503, "")
        } else {
            Reply::ok(preview_html(total, per, page, GID))
        }
    });
    let rig = Rig::new(&site).await;
    let first = rig.registry();
    let queen = first.obtain(gallery(2), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    assert_eq!(finished(&mut events).await, (2, 2, false));
    first.release(&queen, Mode::Download, false).await.unwrap();

    total.store(4, Ordering::SeqCst);
    let second = rig.registry();
    let queen = second.obtain(gallery(4), Mode::Download).unwrap();
    assert_eq!(queen.await_ready().await.unwrap(), 4);
    second.release(&queen, Mode::Download, false).await.unwrap();
}

#[tokio::test]
async fn a_failing_page_fails_the_download() {
    let mut site = Site::new(3);
    site.image = Arc::new(|index, _| {
        if index == 2 {
            Reply::status(404, "")
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    let rig = Rig::new(&site).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    assert_eq!(finished(&mut events).await, (2, 3, true));
    assert_eq!(queen.page_state(2), PageState::Failed);
    // The download is still held: the page is fetched again, and its failure
    // ends the gallery once more.
    queen.request(2, false, false).unwrap();
    assert_eq!(finished(&mut events).await, (2, 3, true));
    assert_eq!(rig.server.under("/img/42/2.jpg").len(), 6);
}

#[tokio::test]
async fn pages_read_before_the_download_are_copied_from_the_cache() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Read).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    let again = registry.obtain(gallery(3), Mode::Download).unwrap();
    assert!(Arc::ptr_eq(&queen, &again));
    assert_eq!(finished(&mut events).await, (3, 3, false));
    assert_eq!(rig.server.under("/img/42/0.jpg").len(), 1);
    assert_eq!(
        std::fs::read(rig.directory().join("00000001.jpg")).unwrap(),
        image_bytes(0)
    );
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;
    assert_eq!(queen.page_image(1).unwrap().data, image_bytes(1));
}

#[tokio::test]
async fn a_metadata_file_that_cannot_be_written_does_not_stop_the_queen() {
    let rig = Rig::new(&Site::new(2)).await;
    let registry = rig.registry();
    let queen = registry.obtain(detailed_with(2), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    finished(&mut events).await;
    std::fs::create_dir(rig.directory().join(".ehviewer")).unwrap();
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    assert!(rig.directory().join(".ehviewer").is_dir());
    assert!(rig.directory().join("ComicInfo.xml").is_file());
    // The cache has the metadata the file could not take.
    assert!(ehviewer_spider::BlobCache::contains(
        rig.info_cache.as_ref(),
        &GID.to_string()
    ));
}

#[tokio::test]
async fn a_reader_request_of_a_downloading_gallery_waits_for_its_page() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(2, false, false).unwrap();
    ready(&mut events, 2).await;
    assert_eq!(queen.page_image(2).unwrap().extension, "jpg");
}

#[tokio::test]
async fn stopping_a_download_ends_its_jobs_before_the_metadata_refresh() {
    let mut site = Site::new(3);
    site.image = Arc::new(|index, _| Reply::ok(image_bytes(index)).stalling_after(1));
    let gate = Arc::new(Notify::new());
    let (asked, mut refreshing) = unbounded_channel();
    let held = Arc::clone(&gate);
    site.metadata = Arc::new(move |_| {
        let _ = asked.send(());
        Reply::status(503, "").gated(Arc::clone(&held))
    });
    let rig = Rig::new(&site).await;
    let registry = Arc::new(rig.registry());
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    until(&mut events, |event| {
        matches!(event, Event::Download { .. }).then_some(())
    })
    .await;

    let stopping = Arc::clone(&registry);
    let release = tokio::spawn(async move {
        stopping
            .release(&queen, Mode::Download, false)
            .await
            .unwrap();
    });
    refreshing.recv().await.expect("the refresh is asked for");
    let partial: Vec<_> = std::fs::read_dir(rig.directory())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().ends_with(".tmp"))
        .collect();
    assert_eq!(partial, Vec::<std::ffi::OsString>::new());
    gate.notify_one();
    release.await.unwrap();
}

#[tokio::test]
async fn a_download_let_go_of_while_read_leaves_requests_and_a_resume_working() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Read).unwrap();
    registry.obtain(gallery(3), Mode::Download).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    assert_eq!(finished(&mut events).await, (3, 3, false));
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();

    // A forced request fetches the page again once the queen is read only.
    std::fs::remove_file(rig.directory().join("00000001.jpg")).unwrap();
    queen.request(0, true, false).unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while queen.page_state(0) != PageState::Finished {
            queen.request(0, false, false).unwrap();
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the page is fetched again");

    registry.obtain(gallery(3), Mode::Download).unwrap();
    assert_eq!(finished(&mut events).await, (3, 3, false));
}

/// The metadata requests the server saw.
fn refreshes(rig: &Rig) -> usize {
    rig.server
        .under("/api.php")
        .iter()
        .filter(|request| request.body_text().contains("gdata"))
        .count()
}
