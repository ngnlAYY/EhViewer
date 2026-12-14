//! The entries that wait for the screens.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::Entry;

/// How many entries wait: the shell keeps as many intents, so an older entry
/// would be dropped there too.
pub const CAPACITY: usize = 4;

/// The entries the platform delivered, oldest first, for the screens to take.
#[derive(Debug, Default)]
pub struct Entries {
    waiting: Mutex<VecDeque<Entry>>,
}

impl Entries {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues `entry`; when [`CAPACITY`] entries wait, the oldest is dropped.
    pub fn push(&self, entry: Entry) {
        let mut waiting = self.lock();
        if waiting.len() == CAPACITY {
            waiting.pop_front();
        }
        waiting.push_back(entry);
    }

    /// Takes every waiting entry, oldest first.
    pub fn take(&self) -> Vec<Entry> {
        self.lock().drain(..).collect()
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
