//! What the loader decodes and how it decides residency and storage.

use ehviewer_reader::picture::{Format, Residency};
use ehviewer_testing::Reply;
use ehviewer_thumbnail::request::Request;

use crate::rig::{Rig, fixture};

fn serving(name: &'static str) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let bytes = fixture(name);
    move |_| Reply::ok(&bytes)
}

async fn residency_of(rig: &Rig, request: &Request) -> Residency {
    rig.thumbnails
        .load(request)
        .await
        .unwrap()
        .unwrap()
        .content()
        .unwrap()
        .residency
}

#[tokio::test]
async fn an_animated_webp_keeps_its_frames_in_software() {
    let rig = Rig::new(serving("animated.webp")).await;
    let loaded = rig
        .thumbnails
        .load(&Request::gallery("a/b.webp", false, None))
        .await
        .unwrap();
    let content = loaded.unwrap().content().unwrap();
    assert!(content.is_animated());
    assert_eq!(content.format, Format::WebP);
    assert_eq!(content.residency, Residency::Software);
}

#[tokio::test]
async fn an_animated_gif_keeps_its_frames() {
    let rig = Rig::new(serving("animated.gif")).await;
    let loaded = rig
        .thumbnails
        .load(&Request::gallery("a/b.gif", false, None))
        .await
        .unwrap();
    let content = loaded.unwrap().content().unwrap();
    assert!(content.is_animated());
    assert_eq!(content.format, Format::Gif);
}

#[tokio::test]
async fn a_still_image_is_hardware_resident_where_the_device_has_hardware_bitmaps() {
    let rig = Rig::new(serving("page.png")).await;
    let request = Request::gallery("a/b.png", false, None);
    assert_eq!(residency_of(&rig, &request).await, Residency::Hardware);
    let old = Rig::with(25, serving("page.png"), |_| {}).await;
    assert_eq!(residency_of(&old, &request).await, Residency::Software);
}

#[tokio::test]
async fn a_border_is_not_cropped() {
    let rig = Rig::new(serving("bordered.png")).await;
    let loaded = rig
        .thumbnails
        .load(&Request::gallery("a/b.png", false, None))
        .await
        .unwrap();
    assert_eq!(loaded.unwrap().width(), 40);
}
