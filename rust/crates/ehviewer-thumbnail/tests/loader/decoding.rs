//! What the loader decodes and how it decides residency and storage.

use ehviewer_reader::picture::{Alpha, Format, Residency};
use ehviewer_thumbnail::loader::PixelFormat;
use ehviewer_thumbnail::request::Request;

use crate::rig::{Rig, fixture};
use crate::server::Reply;

fn serving(name: &'static str) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let bytes = fixture(name);
    move |_| Reply::ok(&bytes)
}

async fn residency_of(rig: &Rig, request: &Request) -> Residency {
    rig.thumbnails
        .load(request)
        .await
        .unwrap()
        .image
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
    let content = loaded.image.unwrap().content().unwrap();
    assert!(content.is_animated());
    assert_eq!(content.format, Format::WebP);
    assert_eq!(content.alpha, Alpha::Premultiplied);
    assert_eq!(content.residency, Residency::Software);
    assert_eq!(loaded.pixels, PixelFormat::Rgba8888);
}

#[tokio::test]
async fn an_animated_gif_keeps_its_frames() {
    let rig = Rig::new(serving("animated.gif")).await;
    let loaded = rig
        .thumbnails
        .load(&Request::gallery("a/b.gif", false, None))
        .await
        .unwrap();
    let content = loaded.image.unwrap().content().unwrap();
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
async fn without_direct_hardware_the_threshold_decides() {
    let rig = Rig::new(serving("page.png")).await;
    let mut request = Request::gallery("a/b.png", false, None);
    request.allow_hardware = false;
    request.hardware_threshold = 48;
    assert_eq!(residency_of(&rig, &request).await, Residency::Hardware);
    rig.thumbnails.clear_memory();
    request.hardware_threshold = 47;
    assert_eq!(residency_of(&rig, &request).await, Residency::Software);
}

#[tokio::test]
async fn before_api_26_an_opaque_still_image_is_stored_in_16_bits() {
    let rig = Rig::with(25, serving("sample.jpg"), |_| {}).await;
    let loaded = rig
        .thumbnails
        .load(&Request::gallery("a/b.jpg", false, None))
        .await
        .unwrap();
    assert_eq!(loaded.pixels, PixelFormat::Rgb565);
    assert_eq!(rig.thumbnails.memory_size(), 16 * 16 * 2);
    let modern = Rig::new(serving("sample.jpg")).await;
    let loaded = modern
        .thumbnails
        .load(&Request::gallery("a/b.jpg", false, None))
        .await
        .unwrap();
    assert_eq!(loaded.pixels, PixelFormat::Rgba8888);
}

#[tokio::test]
async fn a_uniform_border_is_cropped_when_the_request_asks() {
    let rig = Rig::new(serving("bordered.png")).await;
    let mut request = Request::gallery("a/b.png", false, None);
    request.crop_border = true;
    request.allow_hardware = false;
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    let image = loaded.image.unwrap();
    assert_eq!((image.width(), image.height()), (36, 26));
    let plain = rig
        .thumbnails
        .load(&Request::gallery("c/d.png", false, None))
        .await
        .unwrap();
    assert_eq!(plain.image.unwrap().width(), 40);
}
