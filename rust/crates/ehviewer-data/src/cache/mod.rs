//! A bounded cache with SIEVE eviction.
//!
//! A hit marks its entry visited. A new entry goes to the head of a list; when
//! the cache is over its bound, a hand walks from the tail toward the head,
//! clearing visited marks and wrapping to the tail, and evicts the first entry
//! it finds unvisited. The next walk resumes where the hand stopped.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

struct Slot<K, V> {
    key: K,
    value: V,
    visited: bool,
    previous: Option<usize>,
    next: Option<usize>,
}

/// A cache of at most `max_size` entries.
pub struct SieveCache<K, V> {
    positions: HashMap<K, usize>,
    slots: Vec<Option<Slot<K, V>>>,
    vacant: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    hand: Option<usize>,
    max_size: usize,
}

impl<K: Clone + Eq + Hash, V> SieveCache<K, V> {
    /// An empty cache holding at most `max_size` entries; a bound of zero
    /// holds one.
    #[must_use]
    pub fn new(max_size: usize) -> Self {
        Self {
            positions: HashMap::new(),
            slots: Vec::new(),
            vacant: Vec::new(),
            head: None,
            tail: None,
            hand: None,
            max_size: max_size.max(1),
        }
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    /// Whether the cache holds no entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The value of `key`, marking its entry visited.
    pub fn get<Q: Eq + Hash + ?Sized>(&mut self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.get_mut(key).map(|value| &*value)
    }

    /// The value of `key` for changing, marking its entry visited.
    pub fn get_mut<Q: Eq + Hash + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        let index = *self.positions.get(key)?;
        let slot = self.slot_mut(index);
        slot.visited = true;
        Some(&mut slot.value)
    }

    /// Stores `value` under `key` and returns the value it replaces. A
    /// replaced entry keeps its place and its mark; a new entry evicts others
    /// while the cache is over its bound, then becomes the head.
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&index) = self.positions.get(&key) {
            return Some(std::mem::replace(&mut self.slot_mut(index).value, value));
        }
        let index = self.allocate(Slot {
            key: key.clone(),
            value,
            visited: false,
            previous: None,
            next: None,
        });
        self.positions.insert(key, index);
        while self.positions.len() > self.max_size {
            let Some(candidate) = self.eviction_candidate() else {
                break;
            };
            self.take(candidate);
        }
        self.link_at_head(index);
        None
    }

    /// Removes the entry of `key` and returns its value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let index = *self.positions.get(key)?;
        Some(self.take(index))
    }

    fn allocate(&mut self, slot: Slot<K, V>) -> usize {
        if let Some(index) = self.vacant.pop() {
            self.slots[index] = Some(slot);
            index
        } else {
            self.slots.push(Some(slot));
            self.slots.len() - 1
        }
    }

    fn slot(&self, index: usize) -> &Slot<K, V> {
        self.slots[index].as_ref().expect("linked slot is occupied")
    }

    fn slot_mut(&mut self, index: usize) -> &mut Slot<K, V> {
        self.slots[index].as_mut().expect("linked slot is occupied")
    }

    fn eviction_candidate(&mut self) -> Option<usize> {
        let mut candidate = self.hand.or(self.tail);
        while let Some(index) = candidate {
            if !self.slot(index).visited {
                break;
            }
            let slot = self.slot_mut(index);
            slot.visited = false;
            candidate = slot.previous.or(self.tail);
        }
        let index = candidate?;
        self.hand = self.slot(index).previous;
        Some(index)
    }

    fn link_at_head(&mut self, index: usize) {
        let head = self.head;
        self.slot_mut(index).next = head;
        if let Some(head) = head {
            self.slot_mut(head).previous = Some(index);
        }
        self.head = Some(index);
        if self.tail.is_none() {
            self.tail = Some(index);
        }
    }

    /// Unlinks the slot at `index`, forgets its key and returns its value.
    fn take(&mut self, index: usize) -> V {
        let slot = self.slots[index].take().expect("linked slot is occupied");
        self.vacant.push(index);
        self.positions.remove(&slot.key);
        match slot.previous {
            Some(previous) => self.slot_mut(previous).next = slot.next,
            None => self.head = slot.next,
        }
        match slot.next {
            Some(next) => self.slot_mut(next).previous = slot.previous,
            None => self.tail = slot.previous,
        }
        if self.hand == Some(index) {
            self.hand = slot.previous;
        }
        slot.value
    }
}

#[cfg(test)]
mod tests;
