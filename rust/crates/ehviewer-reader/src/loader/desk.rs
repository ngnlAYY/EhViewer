//! The decode desk: the pages a viewer holds, the cached images, the decodes
//! that run, and which page is decoded or given up next.
//!
//! Every page has a need, how soon the reader wants its image. A page a
//! viewer holds is needed now: its decode starts before any other, the page
//! nearest the shown one first, and its image stays cached while it is held,
//! whatever the cache's capacity. Any other page is needed as late as it is
//! far from the pages held around the shown one. A page behind the direction
//! of reading counts as [`BEHIND_WEIGHT`] times as far, among the held pages
//! too: the reader is moving away from it. The window, the pages ahead of
//! the held ones and half as many behind, is decoded before a viewer asks,
//! soonest needed first: a page of it is decoded once its bytes are stored
//! and the cache has room for its image beside the images needed sooner. An
//! image leaves the cache while the cache holds more than its capacity, the
//! one needed last first.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use ehviewer_domain::reader::ReaderPageState;

use super::PageSource;
use crate::memory::{MemoryPolicy, PageCache, Removal};
use crate::page::Page;
use crate::picture::Image;

/// How many times as far a page behind the direction of reading counts as a
/// page ahead.
const BEHIND_WEIGHT: usize = 2;

/// How soon the reader needs a page no viewer holds; less is sooner, and of
/// two pages needed alike the one ahead.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Need {
    distance: usize,
    behind: bool,
}

/// Where the reader is: the shown page, the direction of reading and the
/// pages held without a gap around the shown one.
struct View<'a> {
    held: &'a BTreeSet<usize>,
    shown: usize,
    forward: bool,
    low: usize,
    high: usize,
}

impl<'a> View<'a> {
    fn new(held: &'a BTreeSet<usize>, shown: usize, forward: bool) -> Self {
        let (mut low, mut high) = (shown, shown);
        while low > 0 && held.contains(&(low - 1)) {
            low -= 1;
        }
        while held.contains(&(high + 1)) {
            high += 1;
        }
        Self {
            held,
            shown,
            forward,
            low,
            high,
        }
    }

    /// The need of `index`; `None` for a page a viewer holds.
    fn need(&self, index: usize) -> Option<Need> {
        if self.held.contains(&index) {
            return None;
        }
        let (distance, after) = if index > self.high {
            (index - self.high, true)
        } else if index < self.low {
            (self.low - index, false)
        } else {
            (0, self.forward)
        };
        let behind = after != self.forward;
        let distance = if behind {
            distance.saturating_mul(BEHIND_WEIGHT)
        } else {
            distance
        };
        Some(Need { distance, behind })
    }

    /// The page `distance` pages past the held ones, ahead or behind.
    fn past(&self, distance: usize, ahead: bool, pages: usize) -> Option<usize> {
        if ahead == self.forward {
            self.high
                .checked_add(distance)
                .filter(|index| *index < pages)
        } else {
            self.low.checked_sub(distance)
        }
    }

    /// The window of `ahead` pages over `pages` pages, soonest needed first.
    fn window(&self, ahead: usize, pages: usize) -> Vec<usize> {
        let mut window: Vec<usize> = std::iter::once(Some(self.shown))
            .chain((1..=ahead).map(|distance| self.past(distance, true, pages)))
            .chain((1..=ahead / 2).map(|distance| self.past(distance, false, pages)))
            .flatten()
            .collect();
        window.sort_by_key(|index| self.need(*index));
        window
    }
}

/// A decode that runs.
struct Run {
    /// The bytes its image is expected to take.
    size: usize,
    /// Whether the page was asked for again since the decode started, so its
    /// image is not shown.
    outdated: bool,
}

pub(super) struct Desk {
    cache: PageCache,
    held: BTreeSet<usize>,
    running: HashMap<usize, Run>,
    refetched: Option<usize>,
    shown: usize,
    forward: bool,
    window: usize,
}

impl Desk {
    /// A desk over a cache of `capacity` bytes for a reader on page `shown`,
    /// with a window of `window` pages ahead.
    pub(super) fn new(capacity: usize, shown: usize, window: usize) -> Self {
        Self {
            cache: PageCache::new(capacity),
            held: BTreeSet::new(),
            running: HashMap::new(),
            refetched: None,
            shown,
            forward: true,
            window,
        }
    }

    /// The cached image of `index`.
    pub(super) fn cached(&self, index: usize) -> Option<Arc<Image>> {
        self.cache.get(index)
    }

    /// Whether the cache answers a request of `index`: it has the page's image,
    /// and the page is not being fetched again.
    pub(super) fn answers(&self, index: usize) -> bool {
        self.refetched != Some(index) && self.cache.contains(index)
    }

    /// A viewer holds `index` from now on.
    pub(super) fn hold(&mut self, index: usize) {
        self.held.insert(index);
    }

    /// No viewer holds `index` any more; returns the images the cache has no
    /// room for.
    pub(super) fn let_go(&mut self, index: usize) -> Vec<Removal> {
        self.held.remove(&index);
        self.trim()
    }

    /// The reader shows `index`; a move to another page sets the direction
    /// of reading.
    pub(super) fn show(&mut self, index: usize) {
        if index != self.shown {
            self.forward = index > self.shown;
            self.shown = index;
        }
    }

    /// The bytes of `index` are being fetched again: the image of a decode
    /// that runs is not shown, and no decode of the page starts until
    /// [`Desk::resume`].
    pub(super) fn refetch(&mut self, index: usize) {
        if let Some(run) = self.running.get_mut(&index) {
            run.outdated = true;
        }
        self.refetched = Some(index);
    }

    /// The fetch of the page given to [`Desk::refetch`] was started.
    pub(super) fn resume(&mut self) {
        self.refetched = None;
    }

    /// Every page is decoded again: the images of the decodes that run are
    /// not shown.
    pub(super) fn outdate_all(&mut self) {
        for run in self.running.values_mut() {
            run.outdated = true;
        }
    }

    /// Removes the image of `index`.
    pub(super) fn forget(&mut self, index: usize) -> Vec<Removal> {
        self.cache.remove(index)
    }

    /// Removes every image.
    pub(super) fn forget_all(&mut self) -> Vec<Removal> {
        self.cache.clear()
    }

    /// Removes the images no viewer holds or draws.
    pub(super) fn forget_idle(&mut self) -> Vec<Removal> {
        let held = &self.held;
        self.cache
            .remove_if(|index, image| !held.contains(&index) && image.users() == 1)
    }

    /// The bytes the image of `page` is expected to take: those of its last
    /// image, or of the cached images on average.
    fn estimate(&self, page: &Page, policy: &MemoryPolicy) -> usize {
        match page.bytes() {
            0 => self.cache.mean_size(),
            bytes => policy.entry_size(u64::try_from(bytes).unwrap_or(u64::MAX)),
        }
    }

    /// Whether the cache has room for `size` bytes of `index` beside the
    /// images needed sooner and those being decoded.
    fn admits(&self, view: &View<'_>, index: usize, size: usize) -> bool {
        let need = view.need(index);
        let sooner = self
            .cache
            .bytes_of(|other| other != index && view.need(other) <= need);
        let decoding = self
            .running
            .values()
            .fold(0_usize, |sum, run| sum.saturating_add(run.size));
        sooner.saturating_add(decoding).saturating_add(size) <= self.cache.capacity()
    }

    /// The page to decode next and the bytes its image is expected to take,
    /// while a decoder is free: the held page nearest the shown one, of two
    /// as near the one ahead, then the window.
    pub(super) fn next(
        &self,
        pages: &[Page],
        source: &dyn PageSource,
        policy: &MemoryPolicy,
    ) -> Option<(usize, usize)> {
        if self.running.len() >= policy.decode_concurrency {
            return None;
        }
        let waits = |index: usize| {
            !self.running.contains_key(&index)
                && self.refetched != Some(index)
                && matches!(
                    pages[index].schedule_state(),
                    ReaderPageState::Queued | ReaderPageState::Loading
                )
                && source.stored(index)
        };
        let held = self
            .held
            .iter()
            .copied()
            .filter(|index| waits(*index))
            .min_by_key(|index| {
                let behind = (*index > self.shown) != self.forward;
                let distance = index.abs_diff(self.shown);
                let weight = if behind { BEHIND_WEIGHT } else { 1 };
                (distance.saturating_mul(weight), behind)
            });
        if let Some(index) = held {
            return Some((index, self.estimate(&pages[index], policy)));
        }
        let view = View::new(&self.held, self.shown, self.forward);
        view.window(self.window, pages.len())
            .into_iter()
            .filter(|index| !self.held.contains(index) && waits(*index))
            .find_map(|index| {
                let size = self.estimate(&pages[index], policy);
                self.admits(&view, index, size).then_some((index, size))
            })
    }

    /// The decode of `index`, expected to take `size` bytes, runs.
    pub(super) fn start(&mut self, index: usize, size: usize) {
        self.running.insert(
            index,
            Run {
                size,
                outdated: false,
            },
        );
    }

    /// The decode of `index` ended; true when its image is the one asked
    /// for.
    pub(super) fn finish(&mut self, index: usize) -> bool {
        self.running.remove(&index).is_some_and(|run| !run.outdated)
    }

    /// Stores `image` of `size` bytes for `index`; returns whether the cache
    /// keeps it, and the images that left the cache.
    pub(super) fn store(
        &mut self,
        index: usize,
        image: Arc<Image>,
        size: usize,
    ) -> (bool, Vec<Removal>) {
        let mut removals: Vec<Removal> =
            self.cache.insert(index, image, size).into_iter().collect();
        removals.extend(self.trim());
        (self.cache.contains(index), removals)
    }

    /// Removes the images needed last while the cache holds more than its
    /// capacity; the images of held pages stay.
    fn trim(&mut self) -> Vec<Removal> {
        let view = View::new(&self.held, self.shown, self.forward);
        let mut removals = Vec::new();
        while self.cache.is_over() {
            let Some(removal) = self.cache.evict_last(|index| view.need(index)) else {
                break;
            };
            removals.push(removal);
        }
        removals
    }
}
