//! The network and the disk cache.

use std::time::Duration;

use ehviewer_testing::Reply;
use ehviewer_thumbnail::request::Request;

use crate::rig::{Rig, fixture};

fn png_rig() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let png = fixture("page.png");
    move |_| Reply::ok(&png)
}

#[tokio::test]
async fn a_cover_is_fetched_decoded_and_then_decoded_from_the_disk_cache() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", false, None);
    for _ in 0..2 {
        let image = rig.thumbnails.load(&request).await.unwrap().unwrap();
        assert_eq!((image.size().width, image.size().height), (32, 48));
    }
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
    rig.thumbnails.load(&request).await.unwrap();
    rig.thumbnails.load(&request).await.unwrap();
    assert_eq!(rig.server.hits("/u/me.png"), 1);
}

#[tokio::test]
async fn just_download_stores_the_bytes_and_decodes_nothing() {
    let rig = Rig::new(png_rig()).await;
    let request = Request::gallery("ab/cd/page.png", false, None);
    let warmed = rig
        .thumbnails
        .load(&request.clone().just_download())
        .await
        .unwrap();
    assert!(warmed.is_none());
    assert!(rig.thumbnails.load(&request).await.unwrap().is_some());
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn the_previews_of_one_sprite_share_one_fetch() {
    use ehviewer_domain::contracts::GalleryPreview;
    let rig = Rig::new(png_rig()).await;
    let url = "https://x.hath.network/cm/token1/123-1.png";
    let first = Request::preview(&GalleryPreview::v2(url, 0, "", 0, 16, 24));
    let second = Request::preview(&GalleryPreview::v2(url, 1, "", 16, 16, 24));
    rig.thumbnails.load(&first).await.unwrap();
    rig.thumbnails.load(&second).await.unwrap();
    assert_eq!(rig.server.hits("/cm/token1/123-1.png"), 1);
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
        failed,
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
