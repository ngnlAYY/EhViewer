//! One queen per gallery, with read and download references.

use std::io;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_net::cache_keys::image_key;
use ehviewer_spider::storage::HostDownloads;
use ehviewer_spider::{BlobCache, Directory, Downloads, Error, Event, Mode, Registry, Services};
use ehviewer_testing::site::{GID, Site};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::rig::{Rig, gallery, ready};

/// Downloads whose directory creation reports itself and then waits for the
/// gate to open.
struct Gated {
    inner: Arc<HostDownloads>,
    creating: UnboundedSender<()>,
    gate: Mutex<mpsc::Receiver<()>>,
}

impl Downloads for Gated {
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        if create {
            let _ = self.creating.send(());
            // A closed gate stays open.
            let _ = self.gate.lock().unwrap().recv();
        }
        self.inner.directory(gallery, create)
    }

    fn artists_written(&self, gid: i64, artists: &[String]) {
        self.inner.artists_written(gid, artists);
    }
}

#[tokio::test]
async fn a_download_released_while_its_directory_is_made_fetches_nothing() {
    let rig = Rig::new(&Site::new(3)).await;
    let (creating, mut created) = unbounded_channel();
    let (open, gate) = mpsc::channel();
    let registry = Registry::new(
        Services {
            downloads: Arc::new(Gated {
                inner: Arc::clone(&rig.downloads),
                creating,
                gate: Mutex::new(gate),
            }),
            ..rig.services()
        },
        rig.config.clone().fixed(),
    );
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    created.recv().await.unwrap();
    let release = registry.release(&queen, Mode::Download, false);
    tokio::pin!(release);
    // The release starts while the directory is still being made.
    tokio::select! {
        biased;
        _ = &mut release => panic!("released before the directory was made"),
        () = std::future::ready(()) => {}
    }
    drop(open);
    release.await.unwrap();
    // Every task of the queen has ended once only this reference is left.
    while Arc::strong_count(&queen) > 1 {
        tokio::task::yield_now().await;
    }
    assert_eq!(rig.server.under("/img/").len(), 0);
    assert!(!rig.directory().join("00000001.jpg").exists());
}

#[tokio::test]
async fn a_followed_download_of_stored_pages_reports_its_end() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let (first, mut events) = registry
        .obtain_followed(gallery(3), Mode::Download)
        .unwrap();
    finished(&mut events).await;
    registry
        .release(&first, Mode::Download, false)
        .await
        .unwrap();
    // Every page is stored now, so the next download ends at once.
    let (_, mut events) = registry
        .obtain_followed(gallery(3), Mode::Download)
        .unwrap();
    finished(&mut events).await;
}

/// Waits until a download that stored every page reports its end.
async fn finished(events: &mut UnboundedReceiver<Event>) {
    let wait = async {
        loop {
            if let Event::Finished { failed, .. } = events.recv().await.expect("events") {
                break assert!(!failed);
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("finished");
}

#[tokio::test]
async fn a_gallery_has_one_queen_for_all_its_references() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let first = registry.obtain(gallery(3), Mode::Read).unwrap();
    let second = registry.obtain(gallery(3), Mode::Read).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    registry.release(&first, Mode::Read, false).await.unwrap();
    // One reference is left: the queen still works.
    first.await_ready().await.unwrap();
    let mut events = second.subscribe();
    second.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    registry.release(&second, Mode::Read, false).await.unwrap();
}

#[tokio::test]
async fn a_gallery_has_one_download_reference() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Download).unwrap();
    assert!(matches!(
        registry.obtain(gallery(3), Mode::Download),
        Err(Error::DownloadHeld)
    ));
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    let again = registry.obtain(gallery(3), Mode::Download).unwrap();
    assert!(!Arc::ptr_eq(&queen, &again));
}

#[tokio::test]
async fn a_reference_that_is_not_held_cannot_be_released() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Read).unwrap();
    assert!(matches!(
        registry.release(&queen, Mode::Download, false).await,
        Err(Error::NotHeld)
    ));
    registry.release(&queen, Mode::Read, false).await.unwrap();
    assert!(matches!(
        registry.release(&queen, Mode::Read, false).await,
        Err(Error::NotHeld)
    ));
}

#[tokio::test]
async fn releasing_the_last_reference_stops_the_queen_and_the_next_obtain_restarts() {
    let rig = Rig::new(&Site::new(3)).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(3), Mode::Read).unwrap();
    queen.await_ready().await.unwrap();
    registry.release(&queen, Mode::Read, false).await.unwrap();
    // The metadata was stored: the next queen needs no preview request.
    let again = registry.obtain(gallery(3), Mode::Read).unwrap();
    assert!(!Arc::ptr_eq(&queen, &again));
    assert_eq!(again.await_ready().await.unwrap(), 3);
    assert_eq!(rig.server.under("/g/").len(), 1);
}

#[tokio::test]
async fn clearing_the_cache_needs_no_queen_and_no_request() {
    let rig = Rig::new(&Site::new(3)).await;
    let key = image_key(GID, 2);
    rig.image_cache.write(&key, "jpg", b"page").unwrap();
    rig.registry().clear_cache(GID, 3);
    assert!(!rig.image_cache.contains(&key));
    assert_eq!(rig.server.paths(), [] as [String; 0]);
}
