//! The memory cache of decoded images.
//!
//! Entries are kept by size, least recently used out first. An evicted or
//! replaced entry stays reachable through a weak reference while a caller
//! still holds its image.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

use ehviewer_reader::picture::{Image, Residency};

use crate::loader::PixelFormat;
use crate::locks::Locked;

/// The share of the application's memory class the cache may fill.
const STANDARD_SHARE: f64 = 0.25;
/// The share on a device that reports low RAM.
const LOW_RAM_SHARE: f64 = 0.15;
/// The memory class assumed when the device does not report one.
const DEFAULT_MEMORY_CLASS: u64 = 256 * 1024 * 1024;

/// How many bytes of decoded images the memory cache holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryBudget {
    /// The limit, in bytes.
    pub bytes: u64,
}

impl MemoryBudget {
    /// A quarter of `memory_class_bytes`, the heap the application may use
    /// (256 MiB when it is non-positive); 15% on a device with low RAM.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the share of a byte count is a float product rounded down"
    )]
    pub fn plan(memory_class_bytes: i64, low_ram: bool) -> Self {
        let class = u64::try_from(memory_class_bytes)
            .ok()
            .filter(|class| *class > 0)
            .unwrap_or(DEFAULT_MEMORY_CLASS);
        let share = if low_ram {
            LOW_RAM_SHARE
        } else {
            STANDARD_SHARE
        };
        Self {
            bytes: (share * class as f64) as u64,
        }
    }
}

/// A cached image and how it was made.
#[derive(Debug)]
pub(crate) struct Entry {
    pub(crate) image: Arc<Image>,
    pub(crate) pixels: PixelFormat,
    pub(crate) residency: Residency,
    pub(crate) disk_key: Option<String>,
    pub(crate) size: u64,
}

struct Slot {
    entry: Arc<Entry>,
    used: u64,
}

#[derive(Default)]
struct State {
    strong: HashMap<String, Slot>,
    order: VecDeque<(String, u64)>,
    weak: HashMap<String, Weak<Entry>>,
    weak_ops: u32,
    size: u64,
    clock: u64,
}

impl State {
    fn touch(&mut self, key: String, clock: u64) {
        self.order.push_back((key, clock));
        if self.order.len() > self.strong.len().saturating_mul(4).saturating_add(64) {
            let strong = &self.strong;
            self.order
                .retain(|(k, seq)| strong.get(k).is_some_and(|slot| slot.used == *seq));
        }
    }

    fn evict_oldest(&mut self) {
        while let Some((key, seq)) = self.order.pop_front() {
            if self.strong.get(&key).is_some_and(|slot| slot.used == seq) {
                self.remove(&key);
                return;
            }
        }
    }

    /// Removes the strong entry of `key` and keeps it weakly.
    fn remove(&mut self, key: &str) {
        if let Some(slot) = self.strong.remove(key) {
            self.size -= slot.entry.size;
            self.keep_weakly(key, &slot.entry);
        }
    }

    fn keep_weakly(&mut self, key: &str, entry: &Arc<Entry>) {
        self.weak_ops = self.weak_ops.wrapping_add(1);
        if self.weak_ops.is_multiple_of(64) {
            self.weak.retain(|_, weak| weak.strong_count() > 0);
        }
        self.weak.insert(key.to_owned(), Arc::downgrade(entry));
    }
}

/// Decoded images by key, bounded by their sizes.
pub(crate) struct MemoryCache {
    limit: u64,
    state: Mutex<State>,
}

impl MemoryCache {
    pub(crate) fn new(budget: MemoryBudget) -> Self {
        Self {
            limit: budget.bytes,
            state: Mutex::new(State::default()),
        }
    }

    /// The entry of `key`: the strong one, which becomes the most recently
    /// used, or else one that is still referenced.
    pub(crate) fn get(&self, key: &str) -> Option<Arc<Entry>> {
        let mut state = self.state.locked();
        state.clock += 1;
        let clock = state.clock;
        if let Some(slot) = state.strong.get_mut(key) {
            slot.used = clock;
            let entry = Arc::clone(&slot.entry);
            state.touch(key.to_owned(), clock);
            return Some(entry);
        }
        let entry = state.weak.get(key)?.upgrade();
        if entry.is_none() {
            state.weak.remove(key);
        }
        entry
    }

    /// Stores `entry` under `key`. An entry larger than the limit replaces
    /// nothing and is only kept weakly.
    pub(crate) fn set(&self, key: &str, entry: Arc<Entry>) {
        let mut state = self.state.locked();
        state.remove(key);
        if entry.size > self.limit {
            state.keep_weakly(key, &entry);
            return;
        }
        state.clock += 1;
        let used = state.clock;
        state.size += entry.size;
        state.strong.insert(key.to_owned(), Slot { entry, used });
        state.touch(key.to_owned(), used);
        while state.size > self.limit {
            state.evict_oldest();
        }
    }

    /// Evicts the least recently used entries until at most `bytes` remain.
    pub(crate) fn trim_to(&self, bytes: u64) {
        let mut state = self.state.locked();
        while state.size > bytes {
            state.evict_oldest();
        }
    }

    /// Drops every entry, the weak ones included.
    pub(crate) fn clear(&self) {
        let mut state = self.state.locked();
        state.strong.clear();
        state.order.clear();
        state.weak.clear();
        state.size = 0;
    }

    /// The bytes the strong entries occupy.
    pub(crate) fn size(&self) -> u64 {
        self.state.locked().size
    }
}

#[cfg(test)]
mod tests;
