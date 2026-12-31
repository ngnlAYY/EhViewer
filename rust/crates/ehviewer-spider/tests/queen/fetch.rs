//! Fetching pages: sources, originals and retries.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_spider::Event;
use ehviewer_spider::event::PageState;
use ehviewer_testing::site::{GID, Site, image_bytes, ptoken, viewer_html};
use ehviewer_testing::{Reply, until};

use crate::rig::{Rig, all_ready, failure, gallery, ready};

async fn events_until_ready(
    events: &mut tokio::sync::mpsc::UnboundedReceiver<Event>,
    index: usize,
) -> Vec<Event> {
    let mut seen = Vec::new();
    until(events, |event| {
        seen.push(event.clone());
        matches!(event, Event::PageReady { index: ready } if *ready == index).then_some(())
    })
    .await;
    seen
}

#[tokio::test]
async fn a_requested_page_is_fetched_into_the_read_cache_and_announced() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    assert_eq!(queen.await_ready().await.unwrap(), 7);
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    let seen = events_until_ready(&mut events, 0).await;
    let length = image_bytes(0).len();
    assert!(seen.contains(&Event::Download {
        index: 0,
        content_length: Some(length as u64),
        received: length as u64,
        bytes_read: u32::try_from(length).unwrap(),
    }));
    assert!(seen.contains(&Event::PageSuccess {
        index: 0,
        finished: 1,
        downloaded: 1,
        total: 7,
    }));
    assert_eq!(
        queen.page_state(0),
        ehviewer_spider::event::PageState::Finished
    );
    let page = queen.page_image(0).unwrap();
    assert_eq!(page.extension, "jpg");
    assert_eq!(page.data, image_bytes(0));
    assert_eq!(queen.extension(0).as_deref(), Some("jpg"));
    let mut saved = Vec::new();
    assert!(queen.save(0, &mut saved));
    assert_eq!(saved, image_bytes(0));
    assert_eq!(
        rig.server.paths(),
        ["/g/42/abcdef1234", "/s/0000000000/42-1", "/img/42/0.jpg"]
    );
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(rig.server.under("/img/").len(), 1);
    assert_eq!(queen.extension(1), None);
    assert!(!queen.save(1, &mut Vec::new()));
    rig.registry().clear_cache(GID, 7);
    assert!(queen.page_image(0).is_err());
}

#[tokio::test]
async fn a_page_the_read_cache_evicted_is_fetched_again_when_asked_for() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    // A page that is still stored stays finished.
    queen.preload(&[0], &(0..=6)).unwrap();
    assert_eq!(queen.page_state(0), PageState::Finished);

    rig.registry().clear_cache(GID, 7);
    queen.request(0, false, false).unwrap();
    assert_ne!(queen.page_state(0), PageState::Finished);
    ready(&mut events, 0).await;
    assert_eq!(queen.page_image(0).unwrap().data, image_bytes(0));

    rig.registry().clear_cache(GID, 7);
    queen.preload(&[0], &(0..=6)).unwrap();
    until(&mut events, |event| {
        matches!(event, Event::PageSuccess { index: 0, .. }).then_some(())
    })
    .await;
    assert_eq!(queen.page_image(0).unwrap().data, image_bytes(0));
    assert_eq!(rig.server.under("/img/").len(), 3);
}

#[tokio::test]
async fn the_api_serves_the_pages_after_the_first_with_the_previous_token() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;
    let api = rig.server.under("/api.php");
    assert_eq!(api.len(), 1);
    assert_eq!(api[0].method, "POST");
    let body = api[0].body_text();
    assert!(body.contains("\"showkey\":\"show0\""), "{body}");
    assert!(
        body.contains(&format!("\"imgkey\":\"{}\"", ptoken(1))),
        "{body}"
    );
    assert_eq!(
        api[0].header("Referer"),
        Some(format!("https://e-hentai.org/s/{}/{GID}-1", ptoken(0)).as_str())
    );
    assert_eq!(rig.server.under("/s/").len(), 1);
}

#[tokio::test]
async fn a_failing_api_falls_back_to_the_reader_page() {
    let mut site = Site::new(7);
    site.api = Arc::new(|_, _| Reply::status(500, "broken"));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;
    assert_eq!(rig.server.under("/api.php").len(), 1);
    assert_eq!(rig.server.under("/s/").len(), 2);
    assert_eq!(queen.page_image(1).unwrap().data, image_bytes(1));
}

#[tokio::test]
async fn the_original_image_is_resolved_with_the_reader_page_as_referer() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, true).unwrap();
    ready(&mut events, 0).await;
    let page = queen.page_image(0).unwrap();
    assert_eq!(page.extension, "png");
    assert_eq!(page.data, b"original-0");
    let resolved = rig.server.under("/fullimg/");
    assert_eq!(resolved.len(), 1);
    assert_eq!(
        resolved[0].header("Referer"),
        Some(format!("https://e-hentai.org/s/{}/{GID}-1", ptoken(0)).as_str())
    );
    assert_eq!(
        rig.server.under("/orig/")[0].header("Referer"),
        Some("https://e-hentai.org")
    );
    assert_eq!(rig.server.under("/img/"), [] as [_; 0]);
}

#[tokio::test]
async fn a_failed_original_is_retried_with_the_skip_key() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let mut site = Site::new(7);
    let seen = attempts.clone();
    site.original_file = Arc::new(move |index, _| {
        if seen.fetch_add(1, Ordering::SeqCst) == 0 {
            Reply::status(500, "")
        } else {
            Reply::ok(format!("original-{index}"))
        }
    });
    let rig = {
        let mut rig = Rig::new(&site).await;
        rig.config.download_original = true;
        rig
    };
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    let resolved = rig.server.under("/fullimg/");
    assert_eq!(resolved.len(), 2);
    assert!(!resolved[0].target.contains("nl="));
    assert!(
        resolved[1].target.ends_with("?nl=skip0"),
        "{}",
        resolved[1].target
    );
    assert_eq!(queen.page_image(0).unwrap().data, b"original-0");
}

#[tokio::test]
async fn a_failed_image_is_retried_and_a_page_fails_after_three_attempts() {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut site = Site::new(7);
    let seen = calls.clone();
    site.image = Arc::new(move |index, _| {
        if index == 0 {
            seen.fetch_add(1, Ordering::SeqCst);
            Reply::status(404, "")
        } else if seen.fetch_add(1, Ordering::SeqCst) < 4 {
            Reply::status(500, "")
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    assert_eq!(
        failure(&mut events, 0).await.as_deref(),
        Some("404 Not Found")
    );
    assert_eq!(rig.server.under("/img/").len(), 3);
    assert_eq!(
        queen.page_state(0),
        ehviewer_spider::event::PageState::Failed
    );
    // The first fetch of page 1 is the fourth image request, which fails.
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;
    assert_eq!(rig.server.under("/img/").len(), 3 + 2);
    assert_eq!(queen.page_image(1).unwrap().data, image_bytes(1));
}

#[tokio::test]
async fn a_forced_request_replaces_the_running_fetch_and_asks_for_the_skip_key() {
    let calls = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(tokio::sync::Notify::new());
    let server_gate = Arc::clone(&gate);
    let mut site = Site::new(7);
    let seen = calls.clone();
    site.image = Arc::new(move |index, _| {
        let reply = Reply::ok(image_bytes(index));
        if seen.fetch_add(1, Ordering::SeqCst) == 0 {
            reply.gated(Arc::clone(&server_gate))
        } else {
            reply
        }
    });
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    rig.server.wait_under("/img/", 1).await;
    queen.request(0, true, false).unwrap();
    ready(&mut events, 0).await;
    gate.notify_waiters();
    assert_eq!(rig.server.under("/img/").len(), 2);
    // The replacement reads the page through the API first, then through the
    // reader page with the skip key.
    assert_eq!(rig.server.under("/api.php").len(), 1);
    let pages = rig.server.under("/s/");
    assert_eq!(pages.len(), 2);
    assert!(
        pages[1].target.ends_with("?nl=skip0"),
        "{}",
        pages[1].target
    );
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event, Event::PageFailure { .. }), "{event:?}");
    }
}

#[tokio::test]
async fn a_stored_page_can_be_fetched_again_by_force() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    queen.request(0, true, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(rig.server.under("/img/").len(), 2);
    assert_eq!(
        queen.page_state(0),
        ehviewer_spider::event::PageState::Finished
    );
}

#[tokio::test]
async fn tokens_beyond_the_first_preview_page_come_from_the_page_that_lists_them() {
    let rig = Rig::new(&Site::new(7)).await;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(5, false, false).unwrap();
    ready(&mut events, 5).await;
    assert_eq!(rig.server.under("/g/")[1].target, "/g/42/abcdef1234?p=1");
    assert_eq!(
        rig.server.under("/s/")[0].path(),
        format!("/s/{}/{GID}-6", ptoken(5))
    );
}

#[tokio::test]
async fn the_multi_page_viewer_gives_every_token_at_once() {
    let rig = {
        let mut rig = Rig::new(&Site::new(7)).await;
        rig.config.mpv_available = true;
        rig
    };
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(5, false, false).unwrap();
    ready(&mut events, 5).await;
    queen.request(6, false, false).unwrap();
    ready(&mut events, 6).await;
    assert_eq!(rig.server.under("/mpv/").len(), 1);
    assert_eq!(rig.server.under("/g/").len(), 1);
}

#[tokio::test]
async fn a_failing_viewer_falls_back_to_the_preview_pages() {
    let mut site = Site::new(7);
    site.viewer = Arc::new(|_| Reply::status(503, ""));
    let rig = {
        let mut rig = Rig::new(&site).await;
        rig.config.mpv_available = true;
        rig
    };
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(5, false, false).unwrap();
    ready(&mut events, 5).await;
    assert_eq!(rig.server.under("/mpv/").len(), 1);
    assert_eq!(rig.server.under("/g/").len(), 2);
}

#[tokio::test]
async fn requests_wait_the_configured_delay_between_pages() {
    let rig = {
        let mut rig = Rig::new(&Site::new(7)).await;
        rig.config.delay = Duration::from_millis(300);
        rig
    };
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    let start = std::time::Instant::now();
    queen.request(0, false, false).unwrap();
    queen.request(1, false, false).unwrap();
    all_ready(&mut events, &[0, 1]).await;
    // The first request waits for the delay since the queen was made, the
    // second for the delay since the first.
    assert!(start.elapsed() >= Duration::from_millis(250));
}

#[tokio::test]
async fn a_request_after_the_delay_has_passed_goes_at_once() {
    let delay = Duration::from_hours(1);
    let rig = {
        let mut rig = Rig::new(&Site::new(7)).await;
        rig.config.delay = delay;
        rig
    };
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    // The delay runs from when the queen was made, then from the last
    // request. A wait that grows with the time passed outlasts the wait for
    // the page.
    for index in [0, 1] {
        tokio::time::pause();
        tokio::time::advance(delay * 2).await;
        tokio::time::resume();
        queen.request(index, false, false).unwrap();
        ready(&mut events, index).await;
    }
}

#[tokio::test]
async fn an_empty_token_of_the_viewer_is_looked_up_in_the_preview_pages() {
    let mut site = Site::new(7);
    site.viewer = Arc::new(|_| Reply::ok(viewer_html(&<[String; 7]>::default())));
    let mut rig = Rig::new(&site).await;
    rig.config.mpv_available = true;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(5, false, false).unwrap();
    ready(&mut events, 5).await;
    let pages = rig.server.under("/s/");
    assert_eq!(pages[0].target, format!("/s/{}/{GID}-6", ptoken(5)));
}
