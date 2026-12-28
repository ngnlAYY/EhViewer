//! The queue of the page jobs for a queen's workers.
//!
//! A job joins the queue as it is launched and keeps its [`Place`] until it is
//! given a [`Worker`] or stops waiting. Whenever a worker is free, the waiting
//! job needed most takes it: a forced request first; then, while a reader
//! shows a page, the jobs of that page and of the pages around it, by the
//! reader's [`PageNeed`] and as far as its preload window reaches; then every
//! other job in the order it joined. The order is decided as a worker is given
//! out, and a worker that is given out stays with its job.
//!
//! A worker comes back when its guard drops, and in no other way: a guard that
//! reaches a job which has just stopped waiting drops with its place.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ehviewer_domain::reader::PageNeed;
use ehviewer_locks::Locked;
use tokio::sync::oneshot;

/// The page a reader shows.
#[derive(Clone, Copy)]
struct Reading {
    shown: usize,
    /// How many pages ahead of the shown one the reader preloads.
    window: usize,
    forward: bool,
}

/// When a waiting job is due; less is sooner.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Turn {
    Forced,
    Near(PageNeed),
    Later,
}

struct Waiting {
    page: usize,
    forced: bool,
    worker: oneshot::Sender<Worker>,
}

impl Waiting {
    fn turn(&self, reading: Option<Reading>) -> Turn {
        if self.forced {
            return Turn::Forced;
        }
        reading
            .and_then(|reading| {
                let need = PageNeed::between(self.page, reading.shown, reading.forward);
                need.within(reading.window).then_some(Turn::Near(need))
            })
            .unwrap_or(Turn::Later)
    }
}

struct Queue {
    free: usize,
    /// Counts the jobs that joined, which numbers them in that order.
    joined: u64,
    waiting: BTreeMap<u64, Waiting>,
    reading: Option<Reading>,
}

impl Queue {
    /// Takes a free worker for the job due first, when there is both.
    fn choose(&mut self) -> Option<oneshot::Sender<Worker>> {
        if self.free == 0 {
            return None;
        }
        let reading = self.reading;
        let (&number, _) = self
            .waiting
            .iter()
            .min_by_key(|(number, waiting)| (waiting.turn(reading), **number))?;
        let chosen = self.waiting.remove(&number)?;
        self.free -= 1;
        Some(chosen.worker)
    }
}

/// Gives the free workers to the waiting jobs.
fn hand_out(queue: &Arc<Mutex<Queue>>) {
    loop {
        let chosen = queue.locked().choose();
        let Some(job) = chosen else {
            return;
        };
        // Sent outside the lock: a job that stopped waiting meanwhile sends the
        // guard back, which drops here and hands the worker on.
        drop(job.send(Worker {
            queue: Arc::clone(queue),
        }));
    }
}

/// A fixed number of workers and the jobs waiting for them.
pub(super) struct Workers {
    queue: Arc<Mutex<Queue>>,
}

impl Workers {
    pub(super) fn new(count: usize) -> Self {
        Self {
            queue: Arc::new(Mutex::new(Queue {
                free: count,
                joined: 0,
                waiting: BTreeMap::new(),
                reading: None,
            })),
        }
    }

    /// Queues the job of page `page`; a `forced` one goes first.
    pub(super) fn join(&self, page: usize, forced: bool) -> Place {
        let (sender, receiver) = oneshot::channel();
        let number = {
            let mut queue = self.queue.locked();
            let number = queue.joined;
            queue.joined += 1;
            queue.waiting.insert(
                number,
                Waiting {
                    page,
                    forced,
                    worker: sender,
                },
            );
            number
        };
        hand_out(&self.queue);
        Place {
            queue: Arc::clone(&self.queue),
            number,
            worker: receiver,
        }
    }

    /// A reader that preloads `window` pages shows page `index`; a move to
    /// another page sets the direction of reading.
    pub(super) fn show(&self, index: usize, window: usize) {
        let mut queue = self.queue.locked();
        let forward = queue.reading.is_none_or(|before| {
            if index == before.shown {
                before.forward
            } else {
                index > before.shown
            }
        });
        queue.reading = Some(Reading {
            shown: index,
            window,
            forward,
        });
    }

    /// No reader shows a page any more.
    pub(super) fn forget_reader(&self) {
        self.queue.locked().reading = None;
    }
}

/// One of the workers, held by the job that runs on it.
pub(super) struct Worker {
    queue: Arc<Mutex<Queue>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.queue.locked().free += 1;
        hand_out(&self.queue);
    }
}

/// A job's place in the queue, which dropping it gives up.
pub(super) struct Place {
    queue: Arc<Mutex<Queue>>,
    number: u64,
    worker: oneshot::Receiver<Worker>,
}

impl Place {
    /// Waits for the job's worker, which it gives once. Cancel safe: a worker
    /// that is not taken stays with the place. `None` is not reached while the
    /// place is held, as only its drop takes the job out unserved.
    pub(super) async fn worker(&mut self) -> Option<Worker> {
        (&mut self.worker).await.ok()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        // A worker that was sent and not taken drops after this, with the
        // receiver, so the queue is not locked then.
        self.queue.locked().waiting.remove(&self.number);
    }
}

#[cfg(test)]
mod tests;
