//! The decoded-image cache: a SIEVE cache bounded by bytes.
//!
//! A hit marks its entry visited. A new entry goes to the head; when the
//! cache is over its bound, a hand walks from the oldest entry toward the head,
//! clearing visited marks and wrapping around, and evicts the first entry it
//! finds unvisited. The next walk resumes where the hand stopped. Every
//! removal is returned to the caller, which releases the image.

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
    visited: bool,
}

/// Cached images by page, at most `capacity` bytes by their entry size.
pub(crate) struct PageCache {
    /// Oldest first.
    entries: Vec<Entry>,
    hand: usize,
    total: usize,
    capacity: usize,
}

impl PageCache {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            hand: 0,
            total: 0,
            capacity,
        }
    }

    /// The image of `index`, marking it visited.
    pub(crate) fn get(&mut self, index: usize) -> Option<Arc<Image>> {
        let entry = self.entries.iter_mut().find(|entry| entry.index == index)?;
        entry.visited = true;
        Some(Arc::clone(&entry.image))
    }

    /// Stores `image` of `size` bytes for `index` and returns what left the
    /// cache for it. An entry larger than the capacity is stored with the
    /// capacity as its size, so it displaces every other entry and stays.
    pub(crate) fn put(&mut self, index: usize, image: Arc<Image>, size: usize) -> Vec<Removal> {
        let mut removals = Vec::new();
        if let Some(position) = self.position(index) {
            let old = self.entries.remove(position);
            self.total -= old.size;
            removals.push(Removal::Replaced { image: old.image });
        }
        while self.total + size > self.capacity && !self.entries.is_empty() {
            removals.push(self.evict());
        }
        self.total += size;
        self.entries.push(Entry {
            index,
            image,
            size,
            visited: false,
        });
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
        self.hand = 0;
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

    fn evict(&mut self) -> Removal {
        let mut candidate = if self.hand < self.entries.len() {
            self.hand
        } else {
            0
        };
        while self.entries[candidate].visited {
            self.entries[candidate].visited = false;
            candidate = (candidate + 1) % self.entries.len();
        }
        self.hand = candidate;
        self.take(candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{Alpha, Content, Format, Residency};

    fn image() -> Arc<Image> {
        Image::new(Content {
            width: 1,
            height: 1,
            format: Format::Png,
            alpha: Alpha::Straight,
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
    fn the_oldest_unvisited_entry_is_evicted_first() {
        let mut cache = PageCache::new(30);
        for index in 0..3 {
            assert!(cache.put(index, image(), 10).is_empty());
        }
        assert_eq!(gone(&cache.put(3, image(), 10)), [0]);
        assert!(cache.get(0).is_none());
        assert!(cache.get(1).is_some());
    }

    #[test]
    fn a_visited_entry_survives_one_walk_of_the_hand() {
        let mut cache = PageCache::new(30);
        for index in 0..3 {
            cache.put(index, image(), 10);
        }
        cache.get(0);
        assert_eq!(gone(&cache.put(3, image(), 10)), [1]);
        assert_eq!(gone(&cache.put(4, image(), 10)), [2]);
        // The hand keeps walking toward the newest entries; page 0 lost its mark.
        assert_eq!(gone(&cache.put(5, image(), 10)), [3]);
        assert_eq!(gone(&cache.put(6, image(), 10)), [4]);
        assert!(cache.get(0).is_some());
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
