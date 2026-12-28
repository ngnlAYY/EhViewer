//! Which waiting page a free worker takes, and the stored pages that wait for
//! none.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_net::cache_keys::image_key;
use ehviewer_spider::event::PageState;
use ehviewer_spider::{BlobCache, Event, Mode, Queen, Registry};
use ehviewer_testing::site::{GID, Site, image_bytes};
use ehviewer_testing::{Reply, until};
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::rig::{Rig, all_ready, finished, gallery, ready};

/// A rig with one worker, which page 0 keeps until the gate opens.
struct Held {
    rig: Rig,
    gate: Arc<Notify>,
}

async fn held(pages: usize) -> Held {
    let gate = Arc::new(Notify::new());
    let waits = Arc::clone(&gate);
    let mut site = Site::new(pages);
    site.image = Arc::new(move |index, _| {
        let reply = Reply::ok(image_bytes(index));
        if index == 0 {
            reply.gated(Arc::clone(&waits))
        } else {
            reply
        }
    });
    let mut rig = Rig::new(&site).await;
    rig.config.threads = 1;
    // The held page must not run into the connect timeout.
    rig.config.timing.connect = Duration::from_secs(60);
    Held { rig, gate }
}

impl Held {
    /// A reader of the gallery whose one worker is on page 0.
    async fn reading(&self, pages: i32) -> (Registry, Arc<Queen>, UnboundedReceiver<Event>) {
        let registry = self.rig.registry();
        let queen = registry.obtain(gallery(pages), Mode::Read).unwrap();
        queen.await_ready().await.unwrap();
        let events = queen.subscribe();
        queen.request(0, false, false).unwrap();
        self.rig.server.wait_under("/img/", 1).await;
        (registry, queen, events)
    }

    fn cache(&self, index: i32) {
        self.rig
            .image_cache
            .write(&image_key(GID, index), "jpg", b"cached")
            .unwrap();
    }

    /// The pages whose images the site served, in the order it was asked.
    fn served(&self) -> Vec<usize> {
        self.rig
            .server
            .under("/img/")
            .iter()
            .map(|request| {
                let name = request.path().rsplit('/').next().unwrap();
                name.strip_suffix(".jpg").unwrap().parse().unwrap()
            })
            .collect()
    }
}

#[tokio::test]
async fn the_shown_page_and_those_around_it_are_fetched_before_the_others() {
    let held = held(8).await;
    let (_registry, queen, mut events) = held.reading(8).await;
    queen.preload(&[1, 2, 3, 4, 5, 6, 7], &(0..=7)).unwrap();
    queen.show(5, 2);
    held.gate.notify_one();
    all_ready(&mut events, &[0]).await;
    assert_eq!(finished(&mut events).await, (8, 8, false));
    assert_eq!(held.served(), [0, 5, 6, 7, 4, 1, 2, 3]);
}

#[tokio::test]
async fn a_download_fetches_the_pages_of_its_reader_before_the_rest() {
    let held = held(6).await;
    let registry = held.rig.registry();
    let queen = registry.obtain(gallery(6), Mode::Read).unwrap();
    let (_, mut events) = registry
        .obtain_followed(gallery(6), Mode::Download)
        .unwrap();
    held.rig.server.wait_under("/img/", 1).await;
    queen.show(4, 2);
    held.gate.notify_one();
    assert_eq!(finished(&mut events).await, (6, 6, false));
    assert_eq!(held.served(), [0, 4, 5, 3, 1, 2]);
}

#[tokio::test]
async fn a_download_keeps_its_order_once_its_reader_is_gone() {
    let held = held(6).await;
    let registry = held.rig.registry();
    let reading = registry.obtain(gallery(6), Mode::Read).unwrap();
    let (queen, mut events) = registry
        .obtain_followed(gallery(6), Mode::Download)
        .unwrap();
    held.rig.server.wait_under("/img/", 1).await;
    queen.show(4, 2);
    registry.release(&reading, Mode::Read, false).await.unwrap();
    // No reader is left to say what it shows.
    queen.show(4, 2);
    held.gate.notify_one();
    assert_eq!(finished(&mut events).await, (6, 6, false));
    assert_eq!(held.served(), [0, 1, 2, 3, 4, 5]);
}

#[tokio::test]
async fn a_forced_request_takes_the_next_worker() {
    let held = held(4).await;
    let (_registry, queen, mut events) = held.reading(4).await;
    queen.preload(&[1, 2], &(0..=3)).unwrap();
    queen.show(1, 2);
    queen.request(3, true, false).unwrap();
    held.gate.notify_one();
    all_ready(&mut events, &[0, 3]).await;
    until(&mut events, |event| {
        matches!(event, Event::PageSuccess { index: 2, .. }).then_some(())
    })
    .await;
    assert_eq!(held.served(), [0, 3, 1, 2]);
}

#[tokio::test]
async fn a_stored_page_takes_no_worker() {
    let held = held(3).await;
    let (_registry, queen, mut events) = held.reading(3).await;
    held.cache(2);
    queen.request(2, false, false).unwrap();
    // The one worker is still on page 0.
    ready(&mut events, 2).await;
    assert_eq!(queen.page_state(2), PageState::Finished);
    assert_eq!(queen.page_state(0), PageState::Downloading);
    held.gate.notify_one();
    ready(&mut events, 0).await;
    assert_eq!(held.served(), [0]);
}

#[tokio::test]
async fn a_forced_request_of_a_stored_page_waits_for_a_worker() {
    let held = held(3).await;
    let (_registry, queen, mut events) = held.reading(3).await;
    held.cache(2);
    queen.request(2, true, false).unwrap();
    held.gate.notify_one();
    ready(&mut events, 2).await;
    assert_eq!(held.served(), [0, 2]);
    assert_eq!(queen.page_image(2).unwrap().data, image_bytes(2));
}

#[tokio::test]
async fn looking_for_stored_pages_keeps_the_order_of_the_others() {
    let held = held(5).await;
    let (_registry, queen, mut events) = held.reading(5).await;
    held.cache(2);
    held.cache(4);
    queen.preload(&[1, 2, 3, 4], &(0..=4)).unwrap();
    let mut successes = HashMap::new();
    let mut count = |event: &Event| {
        if let Event::PageSuccess { index, .. } = event {
            *successes.entry(*index).or_insert(0) += 1;
        }
    };
    let mut stored = 0;
    until(&mut events, |event| {
        count(event);
        stored += usize::from(matches!(event, Event::PageSuccess { .. }));
        (stored == 2).then_some(())
    })
    .await;
    held.gate.notify_one();
    until(&mut events, |event| {
        count(event);
        matches!(event, Event::Finished { .. }).then_some(())
    })
    .await;
    assert_eq!(held.served(), [0, 1, 3]);
    assert_eq!(successes, (0..5).map(|index| (index, 1)).collect());
}

#[tokio::test]
async fn a_download_finds_its_stored_pages_while_its_workers_are_busy() {
    let held = held(3).await;
    let directory = held.rig.directory();
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("00000002.jpg"), b"stored").unwrap();
    // Only cached, so it has to be copied into the directory, with a worker.
    held.cache(2);
    let registry = held.rig.registry();
    let (queen, mut events) = registry
        .obtain_followed(gallery(3), Mode::Download)
        .unwrap();
    until(&mut events, |event| {
        matches!(event, Event::PageSuccess { index: 1, .. }).then_some(())
    })
    .await;
    assert_eq!(queen.page_state(2), PageState::None);
    assert!(!directory.join("00000003.jpg").exists());
    held.gate.notify_one();
    assert_eq!(finished(&mut events).await, (3, 3, false));
    assert_eq!(
        std::fs::read(directory.join("00000003.jpg")).unwrap(),
        b"cached"
    );
    assert_eq!(held.served(), [0]);
}
