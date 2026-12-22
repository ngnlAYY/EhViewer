//! One queen per gallery, with read and download references.

use std::sync::Arc;

use ehviewer_net::cache_keys::image_key;
use ehviewer_spider::{BlobCache, Error, Mode};
use ehviewer_testing::site::{GID, Site};

use crate::rig::{Rig, gallery, ready};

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
