//! The network, the disk cache and the memory cache.

use std::time::Duration;

use ehviewer_reader::picture::Residency;
use ehviewer_thumbnail::loader::{Origin, PixelFormat};
use ehviewer_thumbnail::request::{CachePolicy, Request};

use crate::rig::{Rig, fixture};
use crate::server::Reply;

fn png_rig() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let png = fixture("page.png");
    move |_| Reply::ok(&png)
}

#[tokio::test]
async fn a_cover_is_fetched_decoded_and_then_served_from_memory() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", false, None);
    let first = rig.thumbnails.load(&request).await.unwrap();
    let image = first.image.as_ref().unwrap();
    assert_eq!((image.width(), image.height()), (32, 48));
    assert_eq!(first.origin, Origin::Network);
    assert_eq!(first.pixels, PixelFormat::Rgba8888);
    assert_eq!(first.memory_key.as_deref(), Some("ab/cd/page.png"));
    assert_eq!(first.disk_key.as_deref(), Some("ab/cd/page.png"));
    assert_eq!(first.crossfade_millis, Some(300));
    assert!(rig.thumbnails.memory_size() > 0);

    let second = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(second.origin, Origin::MemoryCache);
    assert_eq!(second.crossfade_millis, None);
    assert!(std::sync::Arc::ptr_eq(
        image,
        second.image.as_ref().unwrap()
    ));
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn the_disk_cache_serves_after_the_memory_cache_is_cleared() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", false, None);
    rig.thumbnails.load(&request).await.unwrap();
    rig.thumbnails.clear_memory();
    assert_eq!(rig.thumbnails.memory_size(), 0);
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(loaded.origin, Origin::Disk);
    assert_eq!(loaded.crossfade_millis, Some(300));
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn the_site_selects_the_host_of_a_cover() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", true, None);
    assert!(request.url.starts_with("https://s.exhentai.org/t/"));
    rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(rig.server.hits("/t/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn a_plain_url_is_keyed_by_itself() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::url("https://avatar.test/u/me.png");
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(
        loaded.memory_key.as_deref(),
        Some("https://avatar.test/u/me.png")
    );
    assert_eq!(
        loaded.disk_key.as_deref(),
        Some("https://avatar.test/u/me.png")
    );
    let again = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(again.origin, Origin::MemoryCache);
}

#[tokio::test]
async fn a_disabled_memory_cache_decodes_again_from_the_disk_cache() {
    let rig = Rig::new(png_rig()).await;
    let mut request = Request::gallery("ab/cd/page.png", false, None);
    request.memory_policy = CachePolicy::DISABLED;
    let first = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(first.memory_key, None);
    let second = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(second.origin, Origin::Disk);
    assert_eq!(rig.thumbnails.memory_size(), 0);
}

#[tokio::test]
async fn a_write_only_memory_policy_stores_without_reading() {
    let rig = Rig::new(png_rig()).await;
    let mut request = Request::gallery("ab/cd/page.png", false, None);
    request.memory_policy = CachePolicy {
        read: false,
        write: true,
    };
    rig.thumbnails.load(&request).await.unwrap();
    let again = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(again.origin, Origin::Disk);
    request.memory_policy = CachePolicy::ENABLED;
    let read = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(read.origin, Origin::MemoryCache);
}

#[tokio::test]
async fn a_disabled_disk_cache_fetches_every_time_and_stores_nothing() {
    let rig = Rig::new(png_rig()).await;
    let mut request = Request::gallery("ab/cd/page.png", false, None);
    request.memory_policy = CachePolicy::DISABLED;
    request.disk_policy = CachePolicy::DISABLED;
    let first = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(first.disk_key, None);
    let second = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(second.origin, Origin::Network);
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn a_write_only_disk_policy_refreshes_the_entry_from_the_network() {
    let rig = Rig::new(png_rig()).await;
    let mut request = Request::gallery("ab/cd/page.png", false, None);
    request.memory_policy = CachePolicy::DISABLED;
    rig.thumbnails.load(&request).await.unwrap();
    request.disk_policy = CachePolicy {
        read: false,
        write: true,
    };
    let refreshed = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(refreshed.origin, Origin::Network);
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn just_download_stores_the_bytes_and_nothing_else() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", false, None);
    let warmed = rig
        .thumbnails
        .load(&request.clone().just_download())
        .await
        .unwrap();
    assert!(warmed.image.is_none());
    assert_eq!(warmed.origin, Origin::Network);
    assert_eq!(warmed.memory_key, None);
    assert_eq!(warmed.disk_key.as_deref(), Some("ab/cd/page.png"));
    assert_eq!(rig.thumbnails.memory_size(), 0);
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(loaded.origin, Origin::Disk);
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn the_previews_of_one_sprite_share_one_fetch() {
    use ehviewer_domain::contracts::GalleryPreview;
    let rig = Rig::new(png_rig()).await;
    let url = "https://x.hath.network/cm/token1/123-1.png";
    let first = Request::preview(&GalleryPreview::v2(url, 0, "", 0, 16, 24));
    let second = Request::preview(&GalleryPreview::v2(url, 1, "", 16, 16, 24));
    let one = rig.thumbnails.load(&first).await.unwrap();
    let two = rig.thumbnails.load(&second).await.unwrap();
    assert_eq!(two.origin, Origin::MemoryCache);
    assert_eq!(rig.server.hits("/cm/token1/123-1.png"), 1);
    assert_eq!(one.clip.map(|clip| (clip.x, clip.width)), Some((0, 15)));
    assert_eq!(two.clip.map(|clip| (clip.x, clip.height)), Some((16, 23)));
    assert!(std::sync::Arc::ptr_eq(
        one.image.as_ref().unwrap(),
        two.image.as_ref().unwrap()
    ));
}

#[tokio::test]
async fn an_image_cached_in_hardware_does_not_serve_a_request_that_disallows_it() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", false, None);
    let hardware = rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(
        hardware
            .image
            .as_ref()
            .unwrap()
            .content()
            .unwrap()
            .residency,
        Residency::Hardware
    );
    let mut software = request.clone();
    software.allow_hardware = false;
    software.hardware_threshold = 16;
    let loaded = rig.thumbnails.load(&software).await.unwrap();
    assert_eq!(loaded.origin, Origin::Disk);
    assert_eq!(
        loaded.image.as_ref().unwrap().content().unwrap().residency,
        Residency::Software
    );
}

#[tokio::test(start_paused = true)]
async fn a_slow_server_times_out() {
    let png = fixture("page.png");
    let rig = Rig::with(
        34,
        move |_| Reply::ok(&png).after(Duration::from_secs(2)),
        |config| config.request_timeout = Some(Duration::from_millis(100)),
    )
    .await;
    let failed = rig
        .thumbnails
        .load(&Request::gallery("ab/cd/page.png", false, None))
        .await
        .unwrap_err();
    assert!(matches!(
        failed.error,
        ehviewer_thumbnail::error::Error::Http(ehviewer_http::Error::Timeout)
    ));
}

#[tokio::test(start_paused = true)]
async fn a_request_without_a_timeout_waits_for_the_answer() {
    let png = fixture("page.png");
    let rig = Rig::with(
        34,
        move |_| Reply::ok(&png).after(Duration::from_millis(150)),
        |config| config.request_timeout = None,
    )
    .await;
    rig.thumbnails
        .load(&Request::gallery("ab/cd/page.png", false, None))
        .await
        .unwrap();
}
