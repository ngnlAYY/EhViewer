//! The history visits the screens record, stored in the order they were made
//! on a thread of their own, so opening a gallery does not wait for the disk.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use ehviewer_data::Data;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_locks::Locked;

/// The visits on their way into the history; clones share them.
#[derive(Clone)]
pub struct VisitLog {
    shared: Arc<Shared>,
}

struct Shared {
    data: Arc<Data>,
    queue: Mutex<Queue>,
    /// Wakes the threads that wait for the queue to empty.
    idle: Condvar,
    stored: AtomicU64,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<GalleryItemSummary>,
    /// Whether a writer thread runs.
    writing: bool,
}

impl VisitLog {
    /// A log that stores into the history of `data`.
    pub(in crate::services) fn new(data: Arc<Data>) -> Self {
        Self {
            shared: Arc::new(Shared {
                data,
                queue: Mutex::default(),
                idle: Condvar::new(),
                stored: AtomicU64::new(0),
            }),
        }
    }

    /// Records a visit to `gallery`. The reader knows the gallery on return;
    /// the history holds it once [`Self::wait`] returns or [`Self::stored`]
    /// moved.
    pub fn record(&self, gallery: GalleryItemSummary) {
        self.shared.data.note_listed(&gallery);
        {
            let mut queue = self.shared.queue.locked();
            queue.waiting.push_back(gallery);
            if std::mem::replace(&mut queue.writing, true) {
                return;
            }
        }
        let shared = Arc::clone(&self.shared);
        let spawned = thread::Builder::new()
            .name("history-writer".to_owned())
            .spawn(move || shared.drain());
        if let Err(error) = spawned {
            log::error!("history writer: {error}");
            self.shared.drain();
        }
    }

    /// Blocks until every visit recorded before the call is in the history, so
    /// a read or a removal that follows sees them.
    pub fn wait(&self) {
        let queue = self.shared.queue.locked();
        drop(
            self.shared
                .idle
                .wait_while(queue, |queue| queue.writing)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    /// How many visits have been stored: a history read before this number
    /// moved may miss the newest one.
    #[must_use]
    pub fn stored(&self) -> u64 {
        self.shared.stored.load(Ordering::Acquire)
    }
}

impl Shared {
    fn drain(&self) {
        loop {
            let next = {
                let mut queue = self.queue.locked();
                let next = queue.waiting.pop_front();
                if next.is_none() {
                    queue.writing = false;
                    self.idle.notify_all();
                }
                next
            };
            let Some(gallery) = next else {
                return;
            };
            match self.data.record_history(&gallery) {
                Ok(()) => {
                    self.stored.fetch_add(1, Ordering::Release);
                }
                Err(error) => log::error!("history: {error}"),
            }
        }
    }
}

#[cfg(test)]
mod tests;
