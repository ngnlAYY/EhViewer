//! The queue: order, concurrency, cancellation.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_spider::Event;
use ehviewer_spider::Mode;
use ehviewer_spider::event::PageState;

use crate::rig::{Rig, failure, finished, gallery, ready, until};
use crate::server::Reply;
use crate::site::{Site, image_bytes};

fn image_order(rig: &Rig) -> Vec<String> {
    rig.server
        .under("/img/")
        .iter()
        .map(|request| request.path().to_owned())
        .collect()
}

#[tokio::test]
async fn at_most_the_configured_workers_fetch_at_once() {
    let mut site = Site::new(6);
    site.image = Arc::new(|index, _| {
        Reply::ok(image_bytes(index))
            .after(Duration::from_millis(150))
            .counted()
    });
    let mut rig = Rig::new(&site).await;
    rig.config.threads = 2;
    let queen = rig.queen(gallery(6));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen
        .preload(&[0, 1, 2, 3, 4, 5], &(0..=usize::MAX))
        .unwrap();
    assert_eq!(finished(&mut events).await, (6, 6, false));
    assert_eq!(rig.server.peak(), 2);
    assert_eq!(rig.server.under("/img/").len(), 6);
    assert!(
        queen
            .page_states()
            .iter()
            .all(|state| *state == PageState::Finished)
    );
}

#[tokio::test]
async fn zero_workers_run_as_one() {
    let mut site = Site::new(3);
    site.image = Arc::new(|index, _| {
        Reply::ok(image_bytes(index))
            .after(Duration::from_millis(50))
            .counted()
    });
    let mut rig = Rig::new(&site).await;
    rig.config.threads = 0;
    let queen = rig.queen(gallery(3));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[0, 1, 2], &(0..=2)).unwrap();
    assert_eq!(finished(&mut events).await, (3, 3, false));
    assert_eq!(rig.server.peak(), 1);
}

#[tokio::test]
async fn requests_run_in_the_order_they_were_made() {
    let mut rig = Rig::new(&Site::new(7)).await;
    rig.config.threads = 1;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[3, 1, 2], &(0..=6)).unwrap();
    let mut order = Vec::new();
    while order.len() < 3 {
        let index = until(&mut events, |event| match event {
            Event::PageSuccess { index, .. } => Some(*index),
            _ => None,
        })
        .await;
        order.push(index);
    }
    assert_eq!(order, [3, 1, 2]);
    assert_eq!(
        image_order(&rig),
        ["/img/3.jpg", "/img/1.jpg", "/img/2.jpg"]
    );
}

#[tokio::test]
async fn a_reader_request_queues_behind_the_preloaded_pages() {
    let mut rig = Rig::new(&Site::new(7)).await;
    rig.config.threads = 1;
    let queen = rig.queen(gallery(7));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[4, 5], &(0..=6)).unwrap();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(
        image_order(&rig),
        ["/img/4.jpg", "/img/5.jpg", "/img/0.jpg"]
    );
}

#[tokio::test]
async fn pages_that_leave_the_window_are_cancelled_and_reported() {
    let mut site = Site::new(6);
    site.image =
        Arc::new(|index, _| Reply::ok(image_bytes(index)).after(Duration::from_millis(300)));
    let mut rig = Rig::new(&site).await;
    rig.config.threads = 1;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(6), Mode::Read).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[0, 1, 2, 3], &(0..=3)).unwrap();
    queen.preload(&[0], &(0..=0)).unwrap();
    for index in [1, 2, 3] {
        assert_eq!(
            failure(&mut events, index).await.as_deref(),
            Some("Cancelled")
        );
    }
    ready_or_success(&mut events, 0).await;
    assert_eq!(queen.page_state(0), PageState::Finished);
    assert_eq!(queen.page_state(2), PageState::Failed);
    // A cancelled page is requested again like any failed page.
    queen.request(2, false, false).unwrap();
    ready(&mut events, 2).await;
}

async fn ready_or_success(events: &mut tokio::sync::mpsc::UnboundedReceiver<Event>, index: usize) {
    until(events, |event| match event {
        Event::PageSuccess { index: done, .. } if *done == index => Some(()),
        _ => None,
    })
    .await;
}

#[tokio::test]
async fn a_download_in_flight_is_cancelled_with_its_page() {
    let gate = Arc::new(tokio::sync::Notify::new());
    let server_gate = Arc::clone(&gate);
    let mut site = Site::new(6);
    site.image =
        Arc::new(move |index, _| Reply::ok(image_bytes(index)).gated(Arc::clone(&server_gate)));
    let rig = Rig::new(&site).await;
    let registry = rig.registry();
    let queen = registry.obtain(gallery(6), Mode::Read).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[0], &(0..=0)).unwrap();
    rig.server.wait_under("/img/", 1).await;
    queen.preload(&[], &(4..=5)).unwrap();
    assert_eq!(failure(&mut events, 0).await.as_deref(), Some("Cancelled"));
    assert!(queen.page_image(0).is_err());
    gate.notify_waiters();
}

#[tokio::test]
async fn stopping_cancels_the_fetches_without_reporting_them() {
    let gate = Arc::new(tokio::sync::Notify::new());
    let server_gate = Arc::clone(&gate);
    let mut site = Site::new(6);
    site.image =
        Arc::new(move |index, _| Reply::ok(image_bytes(index)).gated(Arc::clone(&server_gate)));
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(6));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    rig.server.wait_under("/img/", 1).await;
    queen.stop(false).await;
    tokio::task::yield_now().await;
    assert_eq!(queen.page_state(0), PageState::Downloading);
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event, Event::PageFailure { .. }), "{event:?}");
    }
    gate.notify_waiters();
}

#[tokio::test]
async fn a_failed_gallery_reports_the_failure_once_every_page_is_done() {
    let mut site = Site::new(3);
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    site.image = Arc::new(move |index, _| {
        seen.fetch_add(1, Ordering::SeqCst);
        if index == 1 {
            Reply::status(404, "")
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    let rig = Rig::new(&site).await;
    let queen = rig.queen(gallery(3));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[0, 1, 2], &(0..=2)).unwrap();
    assert_eq!(finished(&mut events).await, (2, 3, true));
    assert_eq!(queen.page_state(1), PageState::Failed);
}

#[tokio::test]
async fn a_gallery_that_finished_cleanly_reports_it_once() {
    let rig = Rig::new(&Site::new(2)).await;
    let queen = rig.queen(gallery(2));
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.preload(&[0, 1], &(0..=1)).unwrap();
    assert_eq!(finished(&mut events).await, (2, 2, false));
    queen.request(0, true, false).unwrap();
    ready(&mut events, 0).await;
    let mut completions = 0;
    while let Ok(event) = events.try_recv() {
        completions += usize::from(matches!(event, Event::Finished { .. }));
    }
    assert_eq!(completions, 0);
}

#[tokio::test]
async fn subscribers_that_dropped_their_channel_are_forgotten() {
    let rig = Rig::new(&Site::new(2)).await;
    let queen = rig.queen(gallery(2));
    queen.await_ready().await.unwrap();
    drop(queen.subscribe());
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
}
