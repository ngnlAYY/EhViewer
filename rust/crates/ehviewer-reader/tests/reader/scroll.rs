//! A viewer scrolling over the loader: a page is requested when it enters the
//! viewer and gives its image back when it leaves.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ehviewer_reader::loader::PageLoader;
use ehviewer_reader::picture::Pin;

use crate::fixtures::Scripted;
use crate::loader::{Fake, is_ready, loader_with, ready_image, until};

/// The pages a viewer holds, each with the pin of the image it draws.
struct Viewer<'a> {
    loader: &'a PageLoader,
    held: BTreeMap<usize, Pin>,
    /// How many pages entered without a decoded image.
    waited: usize,
}

impl Viewer<'_> {
    /// Holds the pages of `window` and no others: a page that leaves gives
    /// its image back and cancels its decode, a page that enters is requested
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
}

#[tokio::test]
async fn scrolling_decodes_each_page_once_and_going_back_within_the_cache_decodes_nothing() {
    const PAGE_BYTES: usize = 10;
    let fake = Fake::new(40);
    let decoder = Arc::new(Scripted::new(PAGE_BYTES, Vec::new()));
    // The cache holds thirteen pages.
    let loader = loader_with(&fake, decoder.clone(), 13 * PAGE_BYTES);
    let mut viewer = Viewer {
        loader: &loader,
        held: BTreeMap::new(),
        waited: 0,
    };
    for current in 0..=20_usize {
        viewer.hold(current.saturating_sub(1)..=current + 1).await;
    }
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 22);
    assert_eq!(viewer.waited, 22);

    for current in (10..20_usize).rev() {
        viewer.hold(current - 1..=current + 1).await;
    }
    assert_eq!(
        decoder.calls.load(Ordering::SeqCst),
        22,
        "the pages behind are still cached"
    );
    assert_eq!(viewer.waited, 22, "a cached page is ready as it enters");
}

#[tokio::test]
async fn going_back_past_the_cache_keeps_the_pages_around_the_reader() {
    const PAGE_BYTES: usize = 10;
    let fake = Fake::new(40);
    let decoder = Arc::new(Scripted::new(PAGE_BYTES, Vec::new()));
    // The cache holds thirteen pages.
    let loader = loader_with(&fake, decoder.clone(), 13 * PAGE_BYTES);
    let mut viewer = Viewer {
        loader: &loader,
        held: BTreeMap::new(),
        waited: 0,
    };
    for current in 0..=20_usize {
        viewer.hold(current.saturating_sub(1)..=current + 1).await;
    }
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 22);

    // Pages 9 to 21 are cached; pages 8 down to 2 are decoded again.
    for current in (3..20_usize).rev() {
        viewer.hold(current - 1..=current + 1).await;
    }
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 29);

    // Pages 2 to 14 are cached now, the ones the reader is among.
    for current in 4..=13_usize {
        viewer.hold(current - 1..=current + 1).await;
    }
    assert_eq!(
        decoder.calls.load(Ordering::SeqCst),
        29,
        "the pages around the reader are still cached"
    );
    assert_eq!(viewer.waited, 29, "a cached page is ready as it enters");
}
