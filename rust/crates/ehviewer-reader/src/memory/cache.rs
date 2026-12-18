//! The decoded-image cache: bounded by bytes, it keeps the pages nearest the
//! page the reader requested last.
//!
//! A reader moves among neighbouring pages, and preloads decode around it.
//! When a new entry does not fit, the entry whose page is farthest from the
//! anchor leaves, and of two equally far the one cached longer. Every removal
//! is returned to the caller, which releases the image.

use std::sync::Arc;

use crate::picture::Image;

/// Why an entry left the cache.
#[derive(Debug)]
pub(crate) enum Removal {
    /// The entry was evicted or removed; nothing replaces it.
    Gone {
        /// The page of the entry.
        index: usize,
        /// Its image, which the cache no longer owns.
        image: Arc<Image>,
    },
    /// A new image for the same page replaced it.
    Replaced {
        /// The replaced image.
        image: Arc<Image>,
    },
}

struct Entry {
    index: usize,
    image: Arc<Image>,
    size: usize,
}

/// Cached images by page, at most `capacity` bytes by their entry size.
pub(crate) struct PageCache {
    /// Oldest first.
    entries: Vec<Entry>,
    total: usize,
    capacity: usize,
}

impl PageCache {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            total: 0,
            capacity,
        }
    }

    /// The image of `index`.
    pub(crate) fn get(&self, index: usize) -> Option<Arc<Image>> {
        let position = self.position(index)?;
        Some(Arc::clone(&self.entries[position].image))
    }

    /// Stores `image` of `size` bytes for `index` and returns what left the
    /// cache for it: the entries farthest from `index`, for tests.
    #[cfg(test)]
    pub(crate) fn put(&mut self, index: usize, image: Arc<Image>, size: usize) -> Vec<Removal> {
        self.put_near(index, index, image, size)
    }

    /// Stores `image` of `size` bytes for `index`, evicting the entries
    /// farthest from `anchor` when the cache is over capacity. The image
    /// previously stored for `index` is reported as replaced even when the
    /// new entry does not fit beside `anchor`.
    pub(crate) fn put_near(
        &mut self,
        anchor: usize,
        index: usize,
        image: Arc<Image>,
        size: usize,
    ) -> Vec<Removal> {
        let mut removals = Vec::new();
        if let Some(position) = self.position(index) {
            let old = self.entries.remove(position);
            self.total -= old.size;
            removals.push(Removal::Replaced { image: old.image });
        }
        self.total += size;
        self.entries.push(Entry { index, image, size });
        while self.total > self.capacity && !self.entries.is_empty() {
            removals.push(self.evict(anchor));
        }
        removals
    }

    /// Removes the entry of `index`.
    pub(crate) fn remove(&mut self, index: usize) -> Vec<Removal> {
        self.position(index)
            .map(|position| self.take(position))
            .into_iter()
            .collect()
    }

    /// Removes every entry whose image `condition` accepts.
    pub(crate) fn remove_if(&mut self, condition: impl Fn(&Image) -> bool) -> Vec<Removal> {
        let mut removals = Vec::new();
        let mut position = 0;
        while position < self.entries.len() {
            if condition(&self.entries[position].image) {
                removals.push(self.take(position));
            } else {
                position += 1;
            }
        }
        removals
    }

    /// Removes every entry.
    pub(crate) fn clear(&mut self) -> Vec<Removal> {
        self.total = 0;
        self.entries
            .drain(..)
            .map(|entry| Removal::Gone {
                index: entry.index,
                image: entry.image,
            })
            .collect()
    }

    fn position(&self, index: usize) -> Option<usize> {
        self.entries.iter().position(|entry| entry.index == index)
    }

    fn take(&mut self, position: usize) -> Removal {
        let entry = self.entries.remove(position);
        self.total -= entry.size;
        Removal::Gone {
            index: entry.index,
            image: entry.image,
        }
    }

    /// Removes the entry farthest from page `index`, the oldest of those
    /// equally far. The cache is not empty.
    fn evict(&mut self, index: usize) -> Removal {
        let mut farthest = 0;
        for (position, entry) in self.entries.iter().enumerate() {
            if entry.index.abs_diff(index) > self.entries[farthest].index.abs_diff(index) {
                farthest = position;
            }
        }
        self.take(farthest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{Content, Format, Residency};

    fn image() -> Arc<Image> {
        Image::new(Content {
            width: 1,
            height: 1,
            format: Format::Png,
            residency: Residency::Software,
            frames: Vec::new(),
            plays: None,
        })
    }

    fn gone(removals: &[Removal]) -> Vec<usize> {
        removals
            .iter()
            .filter_map(|removal| match removal {
                Removal::Gone { index, .. } => Some(*index),
                Removal::Replaced { .. } => None,
            })
            .collect()
    }

    #[test]
    fn the_entry_farthest_from_the_new_page_is_evicted_first() {
        let mut cache = PageCache::new(30);
        for index in 0..3 {
            assert!(cache.put(index, image(), 10).is_empty());
        }
        assert_eq!(gone(&cache.put(3, image(), 10)), [0]);
        assert!(cache.get(0).is_none());
        // Going back, the page ahead is the farthest.
        assert_eq!(gone(&cache.put(0, image(), 10)), [3]);
        assert!(cache.get(1).is_some());
        // A jump leaves the old neighbourhood from its far side.
        assert_eq!(gone(&cache.put(20, image(), 10)), [0]);
        assert_eq!(gone(&cache.put(21, image(), 10)), [1]);
    }

    #[test]
    fn of_two_equally_far_entries_the_one_cached_longer_is_evicted() {
        let mut cache = PageCache::new(20);
        cache.put(5, image(), 10);
        cache.put(1, image(), 10);
        assert_eq!(gone(&cache.put(3, image(), 10)), [5]);
        assert_eq!(gone(&cache.put(2, image(), 10)), [1]);
    }

    #[test]
    fn prefetched_entries_far_from_the_anchor_are_evicted_before_the_near_ones() {
        let mut cache = PageCache::new(20);
        cache.put_near(0, 0, image(), 10);
        cache.put_near(0, 1, image(), 10);
        assert_eq!(gone(&cache.put_near(0, 5, image(), 10)), [5]);
        assert!(cache.get(0).is_some());
        assert!(cache.get(1).is_some());
        assert!(cache.get(5).is_none());
    }

    #[test]
    fn an_oversized_entry_displaces_the_others_and_stays() {
        let mut cache = PageCache::new(20);
        cache.put(0, image(), 10);
        cache.put(1, image(), 10);
        assert_eq!(gone(&cache.put(2, image(), 20)), [0, 1]);
        assert!(cache.get(2).is_some());
    }

    #[test]
    fn replacing_a_page_reports_the_old_image_as_replaced() {
        let mut cache = PageCache::new(20);
        cache.put(0, image(), 10);
        let removals = cache.put(0, image(), 10);
        assert!(matches!(removals.as_slice(), [Removal::Replaced { .. }]));
    }

    #[test]
    fn removal_by_page_condition_and_clear_report_what_left() {
        let mut cache = PageCache::new(100);
        let pinned = image();
        let _pin = pinned.pin();
        cache.put(0, Arc::clone(&pinned), 10);
        cache.put(1, image(), 10);
        cache.put(2, image(), 10);
        assert_eq!(gone(&cache.remove(2)), [2]);
        assert!(cache.remove(2).is_empty());
        assert_eq!(gone(&cache.remove_if(|image| image.users() == 1)), [1]);
        assert_eq!(gone(&cache.clear()), [0]);
    }
}
