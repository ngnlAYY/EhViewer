//! Requests of failed and stored pages while their gallery downloads.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ehviewer_spider::event::PageState;
use ehviewer_spider::{Event, Mode, Queen};
use ehviewer_testing::site::{Site, image_bytes};
use ehviewer_testing::{Reply, until};
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::rig::{Rig, failure, finished, gallery, ready};

/// A download of three pages in which page 1 waits for the gate and page 2
/// answers 404 until it is healed.
struct Held {
    rig: Rig,
    queen: Arc<Queen>,
    events: UnboundedReceiver<Event>,
    gate: Arc<Notify>,
    healed: Arc<AtomicBool>,
}

async fn held() -> Held {
    let gate = Arc::new(Notify::new());
    let healed = Arc::new(AtomicBool::new(false));
    let (held, heals) = (Arc::clone(&gate), Arc::clone(&healed));
    let mut site = Site::new(3);
    site.image = Arc::new(move |index, _| match index {
        1 => Reply::ok(image_bytes(index)).gated(Arc::clone(&held)),
        2 if !heals.load(Ordering::SeqCst) => Reply::status(404, ""),
        _ => Reply::ok(image_bytes(index)),
    });
    let mut rig = Rig::new(&site).await;
    // The held page must not run into the connect timeout.
    rig.config.timing.connect = Duration::from_secs(60);
    let (queen, events) = rig
        .registry()
        .obtain_followed(gallery(3), Mode::Download)
        .unwrap();
    Held {
        rig,
        queen,
        events,
        gate,
        healed,
    }
}

fn fetches(rig: &Rig, index: usize) -> usize {
    rig.server.under(&format!("/img/42/{index}.jpg")).len()
}

async fn success(events: &mut UnboundedReceiver<Event>, index: usize) -> (usize, usize) {
    until(events, |event| match event {
        Event::PageSuccess {
            index: stored,
            finished,
            downloaded,
            ..
        } if *stored == index => Some((*finished, *downloaded)),
        _ => None,
    })
    .await
}

fn completions(events: &mut UnboundedReceiver<Event>) -> usize {
    std::iter::from_fn(|| events.try_recv().ok())
        .filter(|event| matches!(event, Event::Finished { .. }))
        .count()
}

#[tokio::test]
async fn a_request_during_a_download_fetches_a_failed_page_again() {
    let mut download = held().await;
    failure(&mut download.events, 2).await;
    download.healed.store(true, Ordering::SeqCst);
    download.queen.request(2, false, false).unwrap();
    ready(&mut download.events, 2).await;
    assert_eq!(download.queen.page_state(2), PageState::Finished);
    download.gate.notify_one();
    assert_eq!(finished(&mut download.events).await, (3, 3, false));
    assert_eq!(completions(&mut download.events), 0);
}

#[tokio::test]
async fn a_page_that_fails_again_is_counted_once_when_the_download_ends() {
    let mut download = held().await;
    failure(&mut download.events, 2).await;
    let first = fetches(&download.rig, 2);
    download.queen.request(2, false, false).unwrap();
    failure(&mut download.events, 2).await;
    assert_eq!(fetches(&download.rig, 2), 2 * first);
    download.gate.notify_one();
    assert_eq!(finished(&mut download.events).await, (2, 3, true));
    assert_eq!(completions(&mut download.events), 0);
}

#[tokio::test]
async fn a_forced_request_during_a_download_fetches_a_stored_page_again() {
    let mut download = held().await;
    // No job runs before the first await, so page 2 never answers 404.
    download.healed.store(true, Ordering::SeqCst);
    success(&mut download.events, 0).await;
    download.queen.request(0, true, false).unwrap();
    success(&mut download.events, 0).await;
    ready(&mut download.events, 0).await;
    assert_eq!(fetches(&download.rig, 0), 2);
    download.gate.notify_one();
    assert_eq!(finished(&mut download.events).await, (3, 3, false));
}

#[tokio::test]
async fn a_forced_request_after_a_finished_download_reports_no_second_completion() {
    let rig = Rig::new(&Site::new(2)).await;
    let registry = rig.registry();
    let (queen, mut events) = registry
        .obtain_followed(gallery(2), Mode::Download)
        .unwrap();
    assert_eq!(finished(&mut events).await, (2, 2, false));
    queen.request(0, true, false).unwrap();
    assert_eq!(success(&mut events, 0).await, (2, 2));
    // A second completion would arrive before the page is announced.
    let mut again = 0;
    let again = until(&mut events, |event| match event {
        Event::Finished { .. } => {
            again += 1;
            None
        }
        Event::PageReady { index: 0 } => Some(again),
        _ => None,
    })
    .await;
    assert_eq!(fetches(&rig, 0), 2);
    assert_eq!(again + completions(&mut events), 0);
}
