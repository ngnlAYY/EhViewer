//! The ways a page fails.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_spider::event::PageState;
use ehviewer_spider::storage::ReadSeek;
use ehviewer_spider::{Directory, Downloads, Event, Fatal, Queen};
use ehviewer_testing::site::{GID, Site, TOKEN, api_markup, image_bytes, page_markup};
use ehviewer_testing::{Reply, until};
use sha1::{Digest, Sha1};

use crate::rig::{Rig, failure, gallery, ready};

/// Requests page `index` and returns the events up to its failure, and the message.
async fn failing(rig: &Rig, index: usize) -> (Arc<Queen>, Vec<Event>, Option<String>) {
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(index, false, false).unwrap();
    let mut seen = Vec::new();
    let message = until(&mut events, |event| {
        seen.push(event.clone());
        match event {
            Event::PageFailure {
                index: failed,
                error,
                ..
            } if *failed == index => Some(error.as_ref().map(ToString::to_string)),
            _ => None,
        }
    })
    .await;
    (queen, seen, message)
}

#[tokio::test]
async fn the_quota_placeholder_is_a_fatal_failure() {
    let mut site = Site::new(7);
    site.page = Arc::new(|index, _| Reply::ok(page_markup(index, "https://ehgt.org/g/509.gif")));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    let fatal = until(&mut events, |event| match event {
        Event::Fatal(fatal) => Some(fatal.clone()),
        _ => None,
    })
    .await;
    assert_eq!(fatal, Fatal::QuotaExceeded);
    assert_eq!(
        failure(&mut events, 0).await.as_deref(),
        Some("Image quota exhausted")
    );
    assert_eq!(rig.server.under("/img/"), [] as [_; 0]);
}

#[tokio::test]
async fn the_quota_placeholder_of_an_api_reply_is_a_fatal_failure() {
    let mut site = Site::new(7);
    site.api =
        Arc::new(|index, _| Reply::ok(api_markup(index, "https://exhentai.org/img/509s.gif")));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    queen.request(1, false, false).unwrap();
    assert_eq!(
        failure(&mut events, 1).await.as_deref(),
        Some("Image quota exhausted")
    );
}

#[tokio::test]
async fn an_empty_answer_is_a_ban() {
    let mut site = Site::new(7);
    site.page = Arc::new(|_, _| Reply::ok(""));
    let rig = Rig::new(&site).await;
    let (_, seen, message) = failing(&rig, 0).await;
    assert_eq!(message.as_deref(), Some("IP banned"));
    assert!(seen.contains(&Event::Fatal(Fatal::IpBanned("IP banned".to_owned()))));
}

#[tokio::test]
async fn an_invalid_page_drops_its_token() {
    let mut site = Site::new(7);
    site.page = Arc::new(|_, _| Reply::ok("Invalid page."));
    let rig = Rig::new(&site).await;
    // A stored token that the site no longer takes, cached before the queen.
    let stale = SpiderInfo {
        gid: GID,
        token: TOKEN.to_owned(),
        pages: 7,
        p_token_map: BTreeMap::from([(0, "0123456789".to_owned()), (1, "abcdefabcd".to_owned())]),
        preview_per_page: -1,
    };
    ehviewer_spider::BlobCache::write(
        rig.info_cache.as_ref(),
        &GID.to_string(),
        "",
        &stale.to_cbor(),
    )
    .unwrap();
    std::fs::create_dir_all(rig.directory()).unwrap();
    std::fs::write(rig.directory().join(".ehviewer"), stale.to_cbor()).unwrap();
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    let fatal = until(&mut events, |event| match event {
        Event::Fatal(fatal) => Some(fatal.clone()),
        _ => None,
    })
    .await;
    assert_eq!(fatal, Fatal::IpBanned("Invalid page.".to_owned()));
    assert_eq!(
        failure(&mut events, 0).await.as_deref(),
        Some("Invalid page.")
    );
    queen.stop(false).await;
    let blob = ehviewer_spider::BlobCache::read(rig.info_cache.as_ref(), &GID.to_string())
        .unwrap()
        .unwrap();
    let info = SpiderInfo::from_cbor(&blob.data).unwrap();
    assert!(!info.p_token_map.contains_key(&0));
    assert!(info.p_token_map.contains_key(&1));
    let filed = std::fs::read(rig.directory().join(".ehviewer")).unwrap();
    let filed = SpiderInfo::from_file(&filed).unwrap();
    assert!(!filed.p_token_map.contains_key(&0));
}

#[tokio::test]
async fn a_failing_status_of_the_reader_page_fails_the_page_without_a_ban() {
    let mut site = Site::new(7);
    site.page = Arc::new(|_, _| Reply::status(503, "<html>down</html>"));
    let rig = Rig::new(&site).await;
    let (_, seen, message) = failing(&rig, 0).await;
    assert_eq!(message.as_deref(), Some("503 Service Unavailable"));
    assert!(!seen.iter().any(|event| matches!(event, Event::Fatal(_))));
    // A failing page read is not retried.
    assert_eq!(rig.server.under("/s/").len(), 1);
}

#[tokio::test]
async fn a_page_without_a_token_fails_after_the_previews_were_asked_twice() {
    let mut site = Site::new(7);
    site.previews = Arc::new(|_, _| {
        Reply::ok(
            "<!doctype html><html><body><div id=\"gdd\"><table><tr><td class=\"gdt1\">Length:</td><td class=\"gdt2\">7 pages</td></tr></table></div><div id=\"gdt\"><a href=\"#page1\"><div title=\"Page 1\" style=\"width:100px;height:150px;background:url(https://img.example/0.jpg)\"></div></a></div></body></html>",
        )
    });
    let rig = Rig::new(&site).await;
    let (queen, _, message) = failing(&rig, 3).await;
    assert_eq!(message.as_deref(), Some("Get pToken error"));
    assert_eq!(rig.server.under("/g/").len(), 3);
    assert_eq!(queen.page_state(3), PageState::Failed);
}

#[tokio::test]
async fn an_image_that_does_not_match_its_hash_fails() {
    let hash = "a".repeat(40);
    let mut site = Site::new(7);
    let url = format!("http://img.test/img/h/{hash}/0.jpg");
    site.page = Arc::new(move |index, _| Reply::ok(page_markup(index, &url)));
    let rig = Rig::new(&site).await;
    let (queen, _, message) = failing(&rig, 0).await;
    let actual = ehviewer_net::hex(&Sha1::digest(image_bytes(0)));
    assert_eq!(
        message,
        Some(format!(
            "File hash mismatch: expected {hash}, but got {actual}\nURL: http://img.test/img/h/{hash}/0.jpg"
        ))
    );
    assert!(queen.page_image(0).is_err());
}

#[tokio::test]
async fn an_image_that_matches_its_hash_is_stored() {
    let hash = ehviewer_net::hex(&Sha1::digest(image_bytes(0)));
    let mut site = Site::new(7);
    let url = format!("http://img.test/img/h/{hash}/0.jpg");
    site.page = Arc::new(move |index, _| Reply::ok(page_markup(index, &url)));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(queen.page_image(0).unwrap().data, image_bytes(0));
}

#[tokio::test]
async fn a_transfer_that_stalls_times_out() {
    let mut site = Site::new(7);
    site.image = Arc::new(|index, _| Reply::ok(image_bytes(index)).stalling_after(3));
    let rig = Rig::new(&site).await;
    let (queen, _, message) = failing(&rig, 0).await;
    assert_eq!(message.as_deref(), Some("Timeout"));
    assert_eq!(rig.server.under("/img/").len(), 3);
    assert!(queen.page_image(0).is_err());
}

#[tokio::test]
async fn a_transfer_whose_head_never_arrives_times_out() {
    let mut site = Site::new(7);
    site.image = Arc::new(|index, _| Reply::ok(image_bytes(index)).after(Duration::from_secs(30)));
    let mut rig = Rig::new(&site).await;
    rig.config.timing.connect = Duration::from_millis(100);
    let (_, _, message) = failing(&rig, 0).await;
    assert_eq!(message.as_deref(), Some("Timeout"));
}

#[tokio::test]
async fn the_speed_watchdog_is_off_at_level_three() {
    let mut site = Site::new(7);
    site.image =
        Arc::new(|index, _| Reply::ok(image_bytes(index)).after(Duration::from_millis(300)));
    let mut rig = Rig::new(&site).await;
    rig.config.timeout_speed_level = 3;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
}

#[tokio::test]
async fn an_original_the_funds_do_not_cover_is_a_fatal_failure() {
    let mut site = Site::new(7);
    site.original = Arc::new(|_, _| Reply::redirect("https://e-hentai.org/bounce_login.php?b=1"));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, true).unwrap();
    let fatal = until(&mut events, |event| match event {
        Event::Fatal(fatal) => Some(fatal.clone()),
        _ => None,
    })
    .await;
    assert_eq!(fatal, Fatal::InsufficientGp);
    assert_eq!(
        failure(&mut events, 0).await.as_deref(),
        Some("Insufficient GP to download original images")
    );
}

/// A download directory whose files cannot be created.
struct Hollow {
    names_fail: AtomicBool,
}

impl Directory for Hollow {
    fn names(&self) -> io::Result<Vec<String>> {
        if self.names_fail.load(Ordering::SeqCst) {
            Err(io::Error::other("listing failed"))
        } else {
            Ok(Vec::new())
        }
    }

    fn exists(&self, _: &str) -> io::Result<bool> {
        Ok(false)
    }

    fn open(&self, _: &str) -> io::Result<Box<dyn Read + Send>> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn open_seekable(&self, _: &str) -> io::Result<Box<dyn ReadSeek>> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn create(&self, _: &str) -> io::Result<Box<dyn Write + Send>> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn rename(&self, _: &str, _: &str) -> io::Result<()> {
        Ok(())
    }

    fn delete(&self, _: &str) -> io::Result<()> {
        Ok(())
    }
}

struct HollowDownloads(Arc<Hollow>);

impl Downloads for HollowDownloads {
    fn directory(
        &self,
        _: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        let _ = create;
        Ok(Some(self.0.clone()))
    }

    fn artists_written(&self, _: i64, _: &[String]) {}
}

fn hollow_services(rig: &Rig, names_fail: bool) -> ehviewer_spider::Services {
    let mut services = rig.services();
    services.downloads = Arc::new(HollowDownloads(Arc::new(Hollow {
        names_fail: AtomicBool::new(names_fail),
    })));
    services
}

#[tokio::test]
async fn a_missing_file_fails_the_page_without_a_retry() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = Queen::new(
        hollow_services(&rig, false),
        rig.config.clone().fixed(),
        gallery(7),
    );
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    assert_eq!(
        failure(&mut events, 0).await.as_deref(),
        Some("entity not found")
    );
    assert_eq!(rig.server.under("/img/").len(), 1);
}

#[tokio::test]
async fn a_directory_that_cannot_be_listed_fails_the_page_before_any_request() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = Queen::new(
        hollow_services(&rig, true),
        rig.config.clone().fixed(),
        gallery(7),
    );
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    assert_eq!(
        failure(&mut events, 0).await.as_deref(),
        Some("listing failed")
    );
    assert_eq!(rig.server.under("/s/"), [] as [_; 0]);
}

#[tokio::test]
async fn an_unreachable_site_fails_the_page_with_the_transport_message() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let rig_server = rig.server;
    drop(rig_server);
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    let message = failure(&mut events, 0).await.unwrap();
    assert!(
        message.starts_with("connect") || message.starts_with("transfer"),
        "{message}"
    );
}
