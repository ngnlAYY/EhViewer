//! The thumbnail of a downloaded gallery.

use std::sync::atomic::Ordering;

use ehviewer_thumbnail::error::Error;
use ehviewer_thumbnail::loader::Origin;
use ehviewer_thumbnail::request::{Download, Request};

use crate::rig::{Rig, fixture};
use crate::server::Reply;

const KEY: &str = "ab/cd/page.png";

fn serving() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let png = fixture("page.png");
    move |_| Reply::ok(&png)
}

fn download(stored_key: Option<&str>) -> Download {
    Download {
        gid: 7,
        dirname: Some("7-Title".to_owned()),
        stored_key: stored_key.map(str::to_owned),
        first_page: false,
    }
}

fn request(download: Download) -> Request {
    Request::gallery(KEY, false, Some(download))
}

#[tokio::test]
async fn a_fetched_thumbnail_is_copied_into_the_download_directory() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    let loaded = rig.thumbnails.load(&request(download(None))).await.unwrap();
    assert_eq!(loaded.origin, Origin::Network);
    assert_eq!(
        std::fs::read(directory.join("thumb.png")).unwrap(),
        fixture("page.png")
    );
    assert_eq!(*rig.fake.recorded.lock().unwrap(), [(7, KEY.to_owned())]);
}

#[tokio::test]
async fn the_thumbnail_file_is_read_without_the_network() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    std::fs::write(directory.join("thumb.png"), fixture("page.png")).unwrap();
    let loaded = rig
        .thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap();
    assert_eq!(loaded.origin, Origin::Disk);
    assert_eq!(loaded.disk_key, None);
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 0);
    assert!(rig.fake.recorded.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_cached_image_skips_the_thumbnail_file_read() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    std::fs::write(directory.join("thumb.png"), fixture("page.png")).unwrap();
    let request = request(download(Some(KEY)));
    rig.thumbnails.load(&request).await.unwrap();
    std::fs::write(directory.join("thumb.png"), b"damaged").unwrap();
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(loaded.origin, Origin::MemoryCache);
}

#[tokio::test]
async fn a_damaged_thumbnail_file_is_fetched_and_overwritten() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    std::fs::write(directory.join("thumb.png"), b"damaged").unwrap();
    let loaded = rig
        .thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap();
    assert_eq!(loaded.origin, Origin::Network);
    assert_eq!(
        std::fs::read(directory.join("thumb.png")).unwrap(),
        fixture("page.png")
    );
}

#[tokio::test]
async fn the_old_thumbnail_file_goes_once_the_new_one_is_read_or_written() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    std::fs::write(directory.join("thumb.jpg"), b"old").unwrap();
    rig.thumbnails.load(&request(download(None))).await.unwrap();
    assert!(!directory.join("thumb.jpg").exists());

    rig.thumbnails.clear_memory();
    std::fs::write(directory.join("thumb.jpg"), b"old").unwrap();
    rig.thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap();
    assert!(!directory.join("thumb.jpg").exists());
}

#[tokio::test]
async fn a_jpeg_thumbnail_file_is_its_own_old_file() {
    let jpeg = fixture("sample.jpg");
    let rig = Rig::new(move |_| Reply::ok(&jpeg)).await;
    let directory = rig.download_directory("7-Title");
    let request = Request::gallery("ab/cd/page.jpg", false, Some(download(None)));
    rig.thumbnails.load(&request).await.unwrap();
    assert!(directory.join("thumb.jpg").exists());
}

#[tokio::test]
async fn a_failed_fetch_writes_nothing() {
    let rig = Rig::new(|_| Reply::status(503, "busy")).await;
    let directory = rig.download_directory("7-Title");
    rig.thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap_err();
    assert!(!directory.join("thumb.png").exists());
}

#[tokio::test]
async fn without_a_disk_cache_entry_the_copy_writes_nothing() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    let mut request = request(download(Some(KEY)));
    request.disk_policy = ehviewer_thumbnail::request::CachePolicy::DISABLED;
    rig.thumbnails.load(&request).await.unwrap();
    assert!(!directory.join("thumb.png").exists());
}

#[tokio::test]
async fn a_missing_directory_loads_remotely_and_writes_nothing() {
    let rig = Rig::new(serving()).await;
    let loaded = rig
        .thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap();
    assert_eq!(loaded.origin, Origin::Network);
    rig.download_directory("7-Title");
    rig.fake.missing.store(true, Ordering::SeqCst);
    rig.thumbnails.clear_memory();
    rig.thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap();
    assert!(!rig.fake.root.join("7-Title/thumb.png").exists());
}

#[tokio::test]
async fn an_unreadable_location_loads_remotely() {
    let rig = Rig::new(serving()).await;
    rig.fake.unreadable.store(true, Ordering::SeqCst);
    let loaded = rig
        .thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap();
    assert_eq!(loaded.origin, Origin::Network);
}

#[tokio::test]
async fn a_local_cover_reads_the_first_page_without_a_thumbnail_file() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    std::fs::write(directory.join("00000001.jpg"), fixture("sample.jpg")).unwrap();
    let download = Download {
        gid: 7,
        dirname: Some("7-Title".to_owned()),
        stored_key: Some("local-7.jpg".to_owned()),
        first_page: true,
    };
    let request = Request::gallery("local-7.jpg", false, Some(download));
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(loaded.origin, Origin::Disk);
    assert!(loaded.image.is_some());
    assert_eq!(rig.server.hits("/local-7.jpg"), 0);
}

#[tokio::test]
async fn a_blank_directory_name_uses_no_downloaded_thumbnail() {
    let rig = Rig::new(serving()).await;
    for dirname in [None, Some("  ".to_owned())] {
        let download = Download {
            gid: 7,
            dirname,
            stored_key: None,
            first_page: false,
        };
        rig.thumbnails.clear_memory();
        rig.thumbnails.load(&request(download)).await.unwrap();
    }
    assert!(rig.fake.recorded.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_changed_key_is_stored_before_anything_else() {
    let rig = Rig::new(serving()).await;
    rig.fake.unstorable.store(true, Ordering::SeqCst);
    let failed = rig
        .thumbnails
        .load(&request(download(Some("old/key.png"))))
        .await
        .unwrap_err();
    assert!(matches!(failed.error, Error::Storage(_)));
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 0);
}

#[tokio::test]
async fn a_key_without_an_extension_has_no_thumbnail_file() {
    let rig = Rig::new(serving()).await;
    rig.download_directory("7-Title");
    let request = Request::gallery("ab/cd/page", false, Some(download(None)));
    let failed = rig.thumbnails.load(&request).await.unwrap_err();
    assert!(matches!(failed.error, Error::NoExtension));
    assert_eq!(
        *rig.fake.recorded.lock().unwrap(),
        [(7, "ab/cd/page".to_owned())]
    );
}

#[tokio::test]
async fn an_unwritable_directory_fails_the_request() {
    let rig = Rig::new(serving()).await;
    let directory = rig.download_directory("7-Title");
    std::fs::create_dir(directory.join("thumb.png")).unwrap();
    let failed = rig
        .thumbnails
        .load(&request(download(Some(KEY))))
        .await
        .unwrap_err();
    assert!(matches!(failed.error, Error::Storage(_)));
}
