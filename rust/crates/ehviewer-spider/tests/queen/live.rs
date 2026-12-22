//! Settings that are read where they are used: per queen, page job, transfer
//! and request.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Config, Mode, Queen, Registry, Source};
use ehviewer_testing::Reply;
use ehviewer_testing::site::{Site, image_bytes};

use crate::rig::{Rig, failure, gallery, ready};

/// A source over a value the test changes.
fn stored(config: Config) -> (Arc<Mutex<Config>>, Source) {
    let cell = Arc::new(Mutex::new(config));
    let reader = Arc::clone(&cell);
    (cell, Arc::new(move || reader.lock().unwrap().clone()))
}

fn following(rig: &Rig, source: Source) -> Arc<Queen> {
    Queen::new(rig.services(), source, gallery(7))
}

#[tokio::test]
async fn a_changed_image_kind_applies_to_the_next_page_job() {
    let rig = Rig::new(&Site::new(7)).await;
    let (cell, source) = stored(rig.config.clone());
    let queen = following(&rig, source);
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(queen.page_image(0).unwrap().data, image_bytes(0));

    cell.lock().unwrap().download_original = true;
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;
    assert_eq!(queen.page_image(1).unwrap().data, b"original-1");
    assert_eq!(rig.server.under("/img/").len(), 1);
    assert_eq!(rig.server.under("/fullimg/").len(), 1);
}

#[tokio::test]
async fn a_changed_site_applies_to_the_next_request() {
    let rig = Rig::new(&Site::new(7)).await;
    let (cell, source) = stored(rig.config.clone());
    let queen = following(&rig, source);
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, true).unwrap();
    ready(&mut events, 0).await;

    cell.lock().unwrap().site = GallerySite::ExHentai;
    queen.request(1, false, true).unwrap();
    ready(&mut events, 1).await;
    let referers: Vec<_> = rig
        .server
        .under("/orig/")
        .iter()
        .map(|request| request.header("Referer").unwrap().to_owned())
        .collect();
    assert_eq!(referers, ["https://e-hentai.org", "https://exhentai.org"]);
}

#[tokio::test]
async fn a_changed_speed_level_applies_to_the_next_transfer() {
    let mut site = Site::new(7);
    site.image = Arc::new(|index, _| {
        let reply = Reply::ok(image_bytes(index));
        if index == 0 {
            reply.stalling_after(3)
        } else {
            reply
        }
    });
    let mut rig = Rig::new(&site).await;
    rig.config.timeout_speed_level = 3;
    let (cell, source) = stored(rig.config.clone());
    let queen = following(&rig, source);
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(1, false, false).unwrap();
    ready(&mut events, 1).await;

    cell.lock().unwrap().timeout_speed_level = 6;
    queen.request(0, false, false).unwrap();
    assert_eq!(failure(&mut events, 0).await.as_deref(), Some("Timeout"));
}

#[tokio::test]
async fn a_running_queen_keeps_its_delay_and_the_next_queen_reads_the_new_one() {
    let rig = Rig::new(&Site::new(7)).await;
    let (cell, source) = stored(rig.config.clone());
    let registry = Registry::new(rig.services(), source);
    let running = registry.obtain(gallery(7), Mode::Read).unwrap();
    running.await_ready().await.unwrap();
    let mut events = running.subscribe();

    cell.lock().unwrap().delay = Duration::from_secs(5);
    let start = std::time::Instant::now();
    running.request(0, false, false).unwrap();
    running.request(1, false, false).unwrap();
    ready(&mut events, 0).await;
    ready(&mut events, 1).await;
    assert!(start.elapsed() < Duration::from_secs(4));
    registry.release(&running, Mode::Read, false).await.unwrap();

    cell.lock().unwrap().delay = Duration::from_millis(600);
    let next = registry.obtain(gallery(7), Mode::Read).unwrap();
    next.await_ready().await.unwrap();
    let mut events = next.subscribe();
    let start = std::time::Instant::now();
    next.request(2, false, false).unwrap();
    next.request(3, false, false).unwrap();
    ready(&mut events, 2).await;
    ready(&mut events, 3).await;
    assert!(start.elapsed() >= Duration::from_millis(500));
}

#[tokio::test]
async fn a_changed_multi_page_viewer_flag_applies_to_the_next_queen() {
    let rig = Rig::new(&Site::new(7)).await;
    let (cell, source) = stored(rig.config.clone());
    let first = following(&rig, Arc::clone(&source));
    first.await_ready().await.unwrap();
    let mut events = first.subscribe();
    cell.lock().unwrap().mpv_available = true;
    first.request(5, false, false).unwrap();
    ready(&mut events, 5).await;
    assert_eq!(rig.server.under("/mpv/"), [] as [_; 0]);

    let next = following(&rig, source);
    next.await_ready().await.unwrap();
    let mut events = next.subscribe();
    next.request(6, false, false).unwrap();
    ready(&mut events, 6).await;
    assert_eq!(rig.server.under("/mpv/").len(), 1);
}
