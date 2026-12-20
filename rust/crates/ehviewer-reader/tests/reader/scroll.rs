//! A viewer scrolling over the loader: a page is requested when it enters the
//! viewer, and its request ends and its image is given back when it leaves.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ehviewer_reader::loader::PageLoader;
use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::Pin;

use crate::fixtures::Scripted;
use crate::loader::{Fake, is_ready, loader_with, ready_image, until};

const PAGE_BYTES: usize = 10;

/// The pages a viewer holds, each with the pin of the image it draws.
struct Viewer<'a> {
    loader: &'a PageLoader,
    held: BTreeMap<usize, Pin>,
    /// How many pages entered without a decoded image.
    waited: usize,
}

impl<'a> Viewer<'a> {
    fn new(loader: &'a PageLoader) -> Self {
        Self {
            loader,
            held: BTreeMap::new(),
            waited: 0,
        }
    }

    /// Holds the pages of `window` and no others: a page that leaves gives
    /// its image back and ends its request, a page that enters is requested
    /// and pinned once it is ready.
    async fn hold(&mut self, window: RangeInclusive<usize>) {
        let gone: Vec<usize> = self
            .held
            .keys()
            .copied()
            .filter(|index| !window.contains(index))
            .collect();
        for index in gone {
            let pin = self.held.remove(&index).expect("the page is held");
            self.loader.release_pin(index, pin);
            self.loader.cancel_request(index);
        }
        for index in window {
            if self.held.contains_key(&index) {
                continue;
            }
            self.loader.request(index).unwrap();
            if !is_ready(&self.loader.pages()[index].status()) {
                self.waited += 1;
            }
            let image = ready_image(&until(self.loader, index, is_ready).await);
            let pin = image.pin().expect("a page that is ready has its image");
            self.held.insert(index, pin);
        }
    }

    /// Shows `current` between its two neighbours and stays until the two
    /// pages past them in the direction of `next` are decoded.
    async fn show(&mut self, current: usize, next: usize) {
        self.loader.set_start_page(current);
        self.hold(current.saturating_sub(1)..=current + 1).await;
        let ahead = if next > current {
            [current + 2, current + 3]
        } else {
            [current.saturating_sub(2), current.saturating_sub(3)]
        };
        for index in ahead {
            until(self.loader, index, is_ready).await;
        }
    }
}

fn is_wait(status: &PageStatus) -> bool {
    matches!(status, PageStatus::Wait)
}

#[tokio::test]
async fn scrolling_decodes_each_page_once_and_going_back_within_the_cache_waits_for_nothing() {
    let fake = Fake::new(40);
    let decoder = Arc::new(Scripted::new(PAGE_BYTES, Vec::new()));
    // The cache holds thirteen pages.
    let loader = loader_with(&fake, decoder.clone(), 13 * PAGE_BYTES);
    let mut viewer = Viewer::new(&loader);
    // No page is stored before it is requested.
    for current in 0..=20_usize {
        viewer.hold(current.saturating_sub(1)..=current + 1).await;
    }
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 22);

    viewer.waited = 0;
    for current in (10..20_usize).rev() {
        viewer.hold(current - 1..=current + 1).await;
    }
    assert_eq!(viewer.waited, 0, "the pages behind are still cached");
}

#[tokio::test]
async fn scrolling_back_and_forth_over_stored_pages_waits_for_nothing() {
    let fake = Fake::stored(40);
    let decoder = Arc::new(Scripted::new(PAGE_BYTES, Vec::new()));
    // The cache holds thirteen pages: the three held ones, the two decoded
    // ahead of them and the eight nearest behind.
    let loader = loader_with(&fake, decoder.clone(), 13 * PAGE_BYTES);
    let mut viewer = Viewer::new(&loader);
    viewer.show(1, 2).await;
    viewer.waited = 0;
    let fetched = fake.fetched_count();

    for current in 2..=20_usize {
        viewer.show(current, current + 1).await;
    }
    assert_eq!(viewer.waited, 0, "a page ahead is decoded before it enters");
    assert_eq!(
        decoder.calls.load(Ordering::SeqCst),
        24,
        "pages 0 to 23 are decoded once"
    );

    // Pages 11 to 23 are cached; pages 10 down to 0 are decoded again, each
    // before it enters.
    for current in (3..20_usize).rev() {
        viewer.show(current, current - 1).await;
    }
    assert_eq!(viewer.waited, 0, "a page behind is cached or decoded again");
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 35);

    // Pages 0 to 12 are cached now; pages 13 to 16 are decoded again.
    for current in 4..=13_usize {
        viewer.show(current, current + 1).await;
    }
    assert_eq!(viewer.waited, 0);
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 39);
    assert_eq!(
        fake.fetched_count(),
        fetched,
        "a page that enters decoded is not fetched"
    );
}

#[tokio::test]
async fn a_page_is_decoded_ahead_only_when_the_cache_has_room_beside_the_pages_needed_sooner() {
    // A page is stored once the viewer asks for it, so none is decoded
    // before the viewer holds its three.
    let fake = Fake::new(10);
    let decoder = Arc::new(Scripted::new(PAGE_BYTES, Vec::new()));
    // The cache holds three pages, as many as the viewer.
    let loader = loader_with(&fake, decoder.clone(), 3 * PAGE_BYTES);
    let mut viewer = Viewer::new(&loader);
    loader.set_start_page(1);
    viewer.hold(0..=2).await;
    fake.store(&loader, 3);
    fake.store(&loader, 4);
    assert!(is_wait(&loader.pages()[3].status()));

    // Page 0 leaves the viewer: its image is behind the reader, so it makes
    // room for the first page ahead, and the second one has no room.
    viewer.hold(1..=2).await;
    until(&loader, 3, is_ready).await;
    until(&loader, 0, is_wait).await;
    assert!(is_wait(&loader.pages()[4].status()));
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 4);
}
