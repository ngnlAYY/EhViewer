//! The entries that wait for the screens.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ehviewer_domain::screen::shell::intent::Intent;
use ehviewer_download::service::Command;

use super::{Entry, Shortcut};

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

    /// Takes the waiting intents of the shell, oldest first; the shortcuts
    /// keep their place.
    pub fn take_shell(&self) -> Vec<Intent> {
        let mut waiting = self.lock();
        let mut intents = Vec::new();
        waiting.retain(|entry| match entry {
            Entry::Shell(intent) => {
                intents.push(intent.clone());
                false
            }
            Entry::Shortcut(_) => true,
        });
        intents
    }

    /// Takes the waiting shortcuts, oldest first, and passes the download
    /// command of each to `start`; the other entries keep their place.
    pub fn apply_shortcuts(&self, mut start: impl FnMut(Command)) {
        let shortcuts: Vec<Shortcut> = {
            let mut waiting = self.lock();
            let shortcuts = waiting
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Shortcut(shortcut) => Some(*shortcut),
                    Entry::Shell(_) => None,
                })
                .collect();
            waiting.retain(|entry| matches!(entry, Entry::Shell(_)));
            shortcuts
        };
        for shortcut in shortcuts {
            start(shortcut.command());
        }
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
