//! The decoded-image cache: the images of pages, bounded by bytes.
//!
//! The cache stores the images and counts their bytes; the loader ranks the
//! pages by how soon the reader needs them and has the cache give up the entry
//! needed last while it holds more than its capacity. Every removal is
//! returned to the caller, which releases the image.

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

/// Cached images by page, counted by their entry size.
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

    /// The bytes the cache is meant to hold.
    pub(crate) fn capacity(&self) -> usize {
        self.capacity
    }

    /// Whether the entries take more than the capacity.
    pub(crate) fn is_over(&self) -> bool {
        self.total > self.capacity
    }

    /// The image of `index`.
    pub(crate) fn get(&self, index: usize) -> Option<Arc<Image>> {
        let position = self.position(index)?;
        Some(Arc::clone(&self.entries[position].image))
    }

    /// Whether `index` has an image.
    pub(crate) fn contains(&self, index: usize) -> bool {
        self.position(index).is_some()
    }

    /// The bytes of the entries whose page `counted` accepts.
    pub(crate) fn bytes_of(&self, counted: impl Fn(usize) -> bool) -> usize {
        self.entries
            .iter()
            .filter(|entry| counted(entry.index))
            .map(|entry| entry.size)
            .sum()
    }

    /// The mean size of an entry; zero while the cache is empty.
    pub(crate) fn mean_size(&self) -> usize {
        self.total.checked_div(self.entries.len()).unwrap_or(0)
    }

    /// Stores `image` of `size` bytes for `index` and returns the image it
    /// replaces. The cache may be over its capacity afterwards.
    pub(crate) fn insert(
        &mut self,
        index: usize,
        image: Arc<Image>,
        size: usize,
    ) -> Option<Removal> {
        let replaced = self.position(index).map(|position| {
            let old = self.entries.remove(position);
            self.total -= old.size;
            Removal::Replaced { image: old.image }
        });
        self.total += size;
        self.entries.push(Entry { index, image, size });
        replaced
    }

    /// Removes the entry `rank` ranks highest, the one cached longer of two
    /// ranked alike; an entry without a rank stays. `None` when no entry has
    /// a rank.
    pub(crate) fn evict_last<K: Ord>(
        &mut self,
        rank: impl Fn(usize) -> Option<K>,
    ) -> Option<Removal> {
        let mut last: Option<(usize, K)> = None;
        for (position, entry) in self.entries.iter().enumerate() {
            if let Some(key) = rank(entry.index)
                && last.as_ref().is_none_or(|(_, highest)| key > *highest)
            {
                last = Some((position, key));
            }
        }
        last.map(|(position, _)| self.take(position))
    }

    /// Removes the entry of `index`.
    pub(crate) fn remove(&mut self, index: usize) -> Vec<Removal> {
        self.position(index)
            .map(|position| self.take(position))
            .into_iter()
            .collect()
    }

    /// Removes every entry whose page and image `condition` accepts.
    pub(crate) fn remove_if(&mut self, condition: impl Fn(usize, &Image) -> bool) -> Vec<Removal> {
        let mut removals = Vec::new();
        let mut position = 0;
        while position < self.entries.len() {
            let entry = &self.entries[position];
            if condition(entry.index, &entry.image) {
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
            playback: None,
            plays: None,
        })
    }

    fn pages(removals: &[Removal]) -> Vec<usize> {
        removals
            .iter()
            .filter_map(|removal| match removal {
                Removal::Gone { index, .. } => Some(*index),
                Removal::Replaced { .. } => None,
            })
            .collect()
    }

    #[test]
    fn the_cache_counts_its_entries_and_says_when_they_are_too_many() {
        let mut cache = PageCache::new(25);
        assert_eq!((cache.capacity(), cache.mean_size()), (25, 0));
        assert!(cache.insert(0, image(), 10).is_none());
        assert!(cache.insert(1, image(), 14).is_none());
        assert!(!cache.is_over());
        assert_eq!(cache.mean_size(), 12);
        assert_eq!(cache.bytes_of(|index| index == 1), 14);
        assert!(cache.insert(2, image(), 10).is_none());
        assert!(cache.is_over());
        assert!(cache.contains(2) && !cache.contains(3));
        assert!(cache.get(0).is_some() && cache.get(3).is_none());
    }

    #[test]
    fn the_entry_ranked_highest_leaves_and_an_entry_without_a_rank_stays() {
        let mut cache = PageCache::new(100);
        for index in 0..4 {
            cache.insert(index, image(), 10);
        }
        // Page 3 has no rank; page 1 ranks highest.
        let rank = |index: usize| [Some(1), Some(5), Some(2), None][index];
        let mut left = Vec::new();
        left.extend(cache.evict_last(rank));
        // Of two entries ranked alike, the one cached longer leaves.
        let alike = |index: usize| (index != 3).then_some(0);
        left.extend(cache.evict_last(alike));
        left.extend(cache.evict_last(alike));
        assert!(cache.evict_last(alike).is_none());
        assert_eq!(pages(&left), [1, 0, 2]);
        assert!(cache.contains(3));
    }

    #[test]
    fn replacing_a_page_reports_the_old_image_as_replaced() {
        let mut cache = PageCache::new(20);
        cache.insert(0, image(), 10);
        let replaced = cache.insert(0, image(), 4);
        assert!(matches!(replaced, Some(Removal::Replaced { .. })));
        assert_eq!(cache.bytes_of(|_| true), 4);
    }

    #[test]
    fn removal_by_page_condition_and_clear_report_what_left() {
        let mut cache = PageCache::new(100);
        let pinned = image();
        let _pin = pinned.pin();
        cache.insert(0, Arc::clone(&pinned), 10);
        cache.insert(1, image(), 10);
        cache.insert(2, image(), 10);
        cache.insert(3, image(), 10);
        assert_eq!(pages(&cache.remove(2)), [2]);
        assert!(cache.remove(2).is_empty());
        let idle = cache.remove_if(|index, image| index != 3 && image.users() == 1);
        assert_eq!(pages(&idle), [1]);
        assert_eq!(pages(&cache.clear()), [0, 3]);
        assert_eq!(cache.bytes_of(|_| true), 0);
    }
}
