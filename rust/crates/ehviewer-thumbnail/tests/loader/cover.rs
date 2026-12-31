//! The cover taken from the first page of a gallery without a thumbnail file.

use std::io::Cursor;
use std::path::Path;

use ehviewer_spider::BlobCache;
use ehviewer_testing::Reply;
use ehviewer_thumbnail::request::{Download, Request};
use image::{ImageFormat, Rgba, RgbaImage};
use sha1::{Digest, Sha1};

use crate::rig::Rig;

pub fn png(width: u32, height: u32, alpha: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbaImage::from_pixel(width, height, Rgba([10, 20, 30, alpha]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

pub fn request() -> Request {
    let download = Download {
        gid: 7,
        dirname: Some("7-Title".to_owned()),
        stored_key: Some("local-7.png".to_owned()),
        first_page: true,
    };
    Request::gallery("local-7.png", false, Some(download))
}

/// The disk cache's name of the cover made of `page`.
fn entry(page: &[u8]) -> String {
    let digest = ehviewer_net::hex(&Sha1::digest(page));
    let key = format!("first-page-cover:{digest}");
    ehviewer_net::hex(&Sha1::digest(key.as_bytes()))
}

async fn rig_with(page: &[u8]) -> (Rig, std::path::PathBuf) {
    let rig = Rig::new(|_| Reply::status(404, "")).await;
    let file = rig.download_directory("7-Title").join("00000001.png");
    std::fs::write(&file, page).unwrap();
    (rig, file)
}

async fn size(rig: &Rig) -> (u32, u32) {
    let image = rig.thumbnails.load(&request()).await.unwrap().unwrap();
    let content = image.content().unwrap();
    (content.width, content.height)
}

fn replace(file: &Path, page: &[u8]) {
    std::fs::write(file, page).unwrap();
}

#[tokio::test]
async fn a_shrunk_cover_is_stored_and_read_again() {
    let page = png(1024, 1280, u8::MAX);
    let (rig, _) = rig_with(&page).await;
    assert_eq!(size(&rig).await, (512, 640));
    assert!(rig.cache.contains(&entry(&page)));
    // A stored entry is the cover: the page is not decoded again.
    rig.cache
        .write(&entry(&page), "200", &png(3, 4, u8::MAX))
        .unwrap();
    assert_eq!(size(&rig).await, (3, 4));
}

#[tokio::test]
async fn a_stored_cover_is_not_shrunk_again() {
    // Half of 2047 rounds up to 1024, which is twice the box.
    let (rig, _) = rig_with(&png(2047, 2048, u8::MAX)).await;
    assert_eq!(size(&rig).await, (1024, 1024));
    assert_eq!(size(&rig).await, (1024, 1024));
}

#[tokio::test]
async fn a_changed_page_makes_another_cover() {
    let (rig, file) = rig_with(&png(1024, 1280, u8::MAX)).await;
    assert_eq!(size(&rig).await, (512, 640));
    replace(&file, &png(1280, 1024, u8::MAX));
    assert_eq!(size(&rig).await, (640, 512));
}

#[tokio::test]
async fn a_damaged_stored_cover_is_made_again() {
    let page = png(1024, 1024, u8::MAX);
    let (rig, _) = rig_with(&page).await;
    rig.cache.write(&entry(&page), "200", b"damaged").unwrap();
    assert_eq!(size(&rig).await, (512, 512));
    let stored = rig.cache.read(&entry(&page)).unwrap().unwrap();
    assert_ne!(stored.data, b"damaged");
}

#[tokio::test]
async fn a_small_or_translucent_cover_is_not_stored() {
    for page in [png(8, 8, u8::MAX), png(1024, 1024, 128)] {
        let (rig, _) = rig_with(&page).await;
        size(&rig).await;
        assert!(!rig.cache.contains(&entry(&page)));
    }
}
