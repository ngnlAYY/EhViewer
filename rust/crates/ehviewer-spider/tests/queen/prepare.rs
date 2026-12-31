//! Resolving the page count and the metadata.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_spider::storage::HostDirectory;
use ehviewer_spider::{BlobCache, Directory, Error, Event, Queen};
use ehviewer_testing::site::{GID, Site, TOKEN, preview_html, ptoken};
use ehviewer_testing::{Reply, until};

use crate::rig::{Rig, gallery, ready};

fn stored(pages: i32) -> SpiderInfo {
    SpiderInfo {
        gid: GID,
        token: TOKEN.to_owned(),
        pages,
        p_token_map: (0..4_i32)
            .map(|index| (index, ptoken(usize::try_from(index).unwrap())))
            .collect(),
        preview_per_page: 4,
    }
}

#[tokio::test]
async fn the_page_count_comes_from_the_first_preview_page() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(3));
    assert_eq!(queen.await_ready().await.unwrap(), 7);
    assert_eq!(queen.size(), 7);
    assert_eq!(queen.gallery().summary.page_count, 7);
    assert_eq!(rig.server.paths(), ["/g/42/abcdef1234"]);
    let mut events = queen.subscribe();
    queen.stop(false).await;
    assert!(events.try_recv().is_err());
    assert_eq!(queen.size(), 7);
}

#[tokio::test]
async fn a_subscriber_sees_the_page_count_event() {
    let rig = Rig::new(&Site::new(2)).await;
    // The first await of the queen runs the preparation on this task.
    let queen = rig.queen(gallery(2));
    let mut events = queen.subscribe();
    queen.await_ready().await.unwrap();
    assert_eq!(events.recv().await, Some(Event::Pages { pages: 2 }));
}

#[tokio::test]
async fn the_metadata_file_of_the_download_directory_replaces_the_preview_request() {
    let rig = Rig::new(&Site::new(7)).await;
    std::fs::create_dir_all(rig.directory()).unwrap();
    let directory = HostDirectory::new(rig.directory());
    directory
        .create(".ehviewer")
        .unwrap()
        .write_all_bytes(&stored(9).to_cbor());
    let queen = rig.queen(gallery(9));
    assert_eq!(queen.await_ready().await.unwrap(), 9);
    assert_eq!(rig.server.paths(), Vec::<String>::new());
}

trait WriteAll {
    fn write_all_bytes(self, bytes: &[u8]);
}

impl WriteAll for Box<dyn std::io::Write + Send> {
    fn write_all_bytes(mut self, bytes: &[u8]) {
        self.write_all(bytes).unwrap();
    }
}

#[tokio::test]
async fn the_text_form_of_the_metadata_file_is_read() {
    let rig = Rig::new(&Site::new(7)).await;
    std::fs::create_dir_all(rig.directory()).unwrap();
    std::fs::write(
        rig.directory().join(".ehviewer"),
        format!("v2\n0\n{GID}\n{TOKEN}\nread\n1\n4\n8\n0 {}\n", ptoken(0)),
    )
    .unwrap();
    let queen = rig.queen(gallery(8));
    assert_eq!(queen.await_ready().await.unwrap(), 8);
    assert_eq!(rig.server.paths(), Vec::<String>::new());
}

#[tokio::test]
async fn the_cached_metadata_is_used_when_the_directory_has_none() {
    let rig = Rig::new(&Site::new(7)).await;
    rig.info_cache
        .write(&GID.to_string(), "", &stored(6).to_cbor())
        .unwrap();
    let queen = rig.queen(gallery(6));
    assert_eq!(queen.await_ready().await.unwrap(), 6);
    assert_eq!(rig.server.paths(), Vec::<String>::new());
}

#[tokio::test]
async fn metadata_of_another_gallery_is_ignored() {
    let rig = Rig::new(&Site::new(7)).await;
    let mut other = stored(6);
    other.token = "ffffffffff".to_owned();
    rig.info_cache
        .write(&GID.to_string(), "", &other.to_cbor())
        .unwrap();
    let queen = rig.queen(gallery(3));
    assert_eq!(queen.await_ready().await.unwrap(), 7);
}

#[tokio::test]
async fn the_declared_page_count_stands_in_when_the_site_cannot_be_read() {
    let mut site = Site::new(7);
    site.previews = Arc::new(|_, _| Reply::status(503, ""));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(5));
    assert_eq!(queen.await_ready().await.unwrap(), 5);
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    let message = crate::rig::failure(&mut events, 0).await;
    assert_eq!(message.as_deref(), Some("Get pToken error"));
}

/// A site of seven pages whose preview pages fail while the flag is set.
fn unreachable_previews() -> (Site, Arc<AtomicBool>) {
    let down = Arc::new(AtomicBool::new(true));
    let mut site = Site::new(7);
    let failing = Arc::clone(&down);
    site.previews = Arc::new(move |preview, _| {
        if failing.load(Ordering::SeqCst) {
            Reply::status(503, "")
        } else {
            Reply::ok(preview_html(7, 4, preview, GID))
        }
    });
    (site, down)
}

#[tokio::test]
async fn one_failed_metadata_read_speaks_for_the_jobs_launched_before_it() {
    let (site, down) = unreachable_previews();
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let preparing = rig.server.under("/g/").len();
    let mut events = queen.subscribe();
    queen.preload(&[0, 1, 2], &(0..=2)).unwrap();
    let mut failed = 0;
    until(&mut events, |event| {
        failed += usize::from(matches!(event, Event::PageFailure { .. }));
        (failed == 3).then_some(())
    })
    .await;
    assert_eq!(rig.server.under("/g/").len(), 2 * preparing);

    // A request made after the failure reads the metadata again.
    down.store(false, Ordering::SeqCst);
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;
    assert_eq!(queen.size(), 7);
}

#[tokio::test]
async fn a_gallery_without_a_usable_page_count_is_not_ready() {
    let mut site = Site::new(7);
    site.previews = Arc::new(|_, _| Reply::status(503, ""));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(0));
    assert!(matches!(queen.await_ready().await, Err(Error::NoPages)));
    assert!(matches!(
        queen.request(0, false, false),
        Err(Error::NotReady)
    ));
    assert!(matches!(queen.await_ready().await, Err(Error::NoPages)));
    assert_eq!(queen.size(), 0);
}

#[tokio::test]
async fn more_pages_than_the_reader_supports_are_refused() {
    let rig = Rig::new(&Site::new(7)).await;
    rig.info_cache
        .write(&GID.to_string(), "", &stored(100_001).to_cbor())
        .unwrap();
    let queen = rig.queen(gallery(100_001));
    assert!(matches!(queen.await_ready().await, Err(Error::NoPages)));
}

#[tokio::test]
async fn requests_outside_the_gallery_are_refused() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(3));
    queen.await_ready().await.unwrap();
    assert!(matches!(
        queen.request(7, false, false),
        Err(Error::PageOutOfRange { index: 7, pages: 7 })
    ));
    assert!(matches!(
        queen.preload(&[0, 9], &(0..=9)),
        Err(Error::PageOutOfRange { index: 9, pages: 7 })
    ));
    assert_eq!(
        queen.page_state(99),
        ehviewer_spider::event::PageState::None
    );
}

#[tokio::test]
async fn stopping_stores_the_metadata_in_the_cache() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen: Arc<Queen> = rig.queen(gallery(3));
    queen.await_ready().await.unwrap();
    queen.stop(false).await;
    let blob = rig.info_cache.read(&GID.to_string()).unwrap().unwrap();
    let info = SpiderInfo::from_cbor(&blob.data).unwrap();
    assert_eq!((info.pages, info.preview_per_page), (7, 4));
    assert_eq!(info.p_token_map.len(), 4);
}

#[tokio::test]
async fn a_storage_failure_while_looking_up_the_directory_is_reported() {
    use ehviewer_domain::contracts::GalleryItemSummary;
    struct Broken;
    impl ehviewer_spider::Downloads for Broken {
        fn directory(
            &self,
            _: &GalleryItemSummary,
            _: bool,
        ) -> std::io::Result<Option<Arc<dyn Directory>>> {
            Err(std::io::Error::other("no storage"))
        }
        fn artists_written(&self, _: i64, _: &[String]) {}
    }
    let rig = Rig::new(&Site::new(7)).await;
    let mut services = rig.services();
    services.downloads = Arc::new(Broken);
    let queen = Queen::new(services, rig.config.clone().fixed(), gallery(3));
    let error = queen.await_ready().await.unwrap_err();
    assert!(matches!(&error, Error::Storage(inner) if inner.to_string() == "no storage"));
    assert_eq!(rig.server.paths(), Vec::<String>::new());
}
