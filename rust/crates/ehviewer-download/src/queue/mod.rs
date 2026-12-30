//! The download queue: one download at a time over the library.
//!
//! A [`Manager`] applies the commands (start, stop, delete) through the
//! domain's queue reducer, persists the state changes, reports them as events
//! and runs the current download: it takes a download reference of the
//! gallery's queen from the registry, follows the queen's events, aggregates
//! speed and progress, archives a finished gallery when the settings ask for
//! it and finishes the task.

mod apply;
mod commands;
mod release;
mod speed;
mod worker;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Queen, Registry};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::error::Error;
use crate::library::Library;
use crate::sort_mode;
use ehviewer_locks::Locked;

/// The timing of the speed measurement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pacing {
    /// The length of the rolling window the speed is measured over.
    pub speed_window: Duration,
    /// How often the speed and the remaining time are reported.
    pub speed_sample: Duration,
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            speed_window: Duration::from_secs(1),
            speed_sample: Duration::from_secs(1),
        }
    }
}

/// The queen reference the running download holds.
struct Held {
    queen: Arc<Queen>,
    save_as_cbz: bool,
}

struct Current {
    gallery_id: i64,
    /// Tells the callbacks of this run from those of an earlier one.
    token: u64,
    task: Option<JoinHandle<()>>,
    held: Option<Held>,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<i64>,
    current: Option<Current>,
    /// Whether the plan being applied starts a download that is not running
    /// yet.
    starting: bool,
    /// Whether the plan being applied ends the running download and its new
    /// states are not stored yet.
    ending: bool,
    tokens: u64,
    /// The galleries whose download directory a released queen or a cleanup
    /// may still change; the channel closes when it no longer does.
    stopping: HashMap<i64, watch::Receiver<()>>,
}

/// Reads the gallery site as stored now.
pub type SiteSource = Arc<dyn Fn() -> GallerySite + Send + Sync>;

/// The download queue.
pub struct Manager {
    library: Arc<Library>,
    registry: Arc<Registry>,
    engine: Engine,
    site: SiteSource,
    pacing: Pacing,
    /// Serialises the commands and the progress callbacks.
    gate: tokio::sync::Mutex<()>,
    queue: Mutex<Queue>,
}

impl Manager {
    /// A manager over `library` that fetches through `registry`. `engine`
    /// and `site`, read when an archive is written, serve its metadata refresh.
    ///
    /// The list is ordered by the sort mode of the settings, unless that is the
    /// default order the database already gives.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub fn new(
        library: Arc<Library>,
        registry: Arc<Registry>,
        engine: Engine,
        site: SiteSource,
        pacing: Pacing,
    ) -> Result<Arc<Self>, Error> {
        let mode = library.settings()?.sort_mode;
        if mode != sort_mode::DEFAULT {
            library.sort(mode)?;
        }
        let queens = Arc::downgrade(&registry);
        library.before_removal(move |gallery_id| {
            if let Some(registry) = queens.upgrade() {
                registry.let_go_of_directory(gallery_id);
            }
        });
        Ok(Arc::new(Self {
            library,
            registry,
            engine,
            site,
            pacing,
            gate: tokio::sync::Mutex::new(()),
            queue: Mutex::new(Queue::default()),
        }))
    }

    /// The download list and labels.
    #[must_use]
    pub fn library(&self) -> &Arc<Library> {
        &self.library
    }

    /// The pending stop of `gallery_id`: the release of its last run or the
    /// cleanup after it, while it has not ended.
    fn stopping(&self, gallery_id: i64) -> Option<watch::Receiver<()>> {
        self.queue
            .locked()
            .stopping
            .get(&gallery_id)
            .filter(|stop| stop.has_changed().is_ok())
            .cloned()
    }

    /// Takes the gate at a moment when `gallery_id` is not stopping.
    async fn gate_when_stopped(&self, gallery_id: i64) -> tokio::sync::MutexGuard<'_, ()> {
        loop {
            let gate = self.gate.lock().await;
            let Some(stop) = self.stopping(gallery_id) else {
                return gate;
            };
            drop(gate);
            stopped(stop).await;
        }
    }

    /// Whether a listed download that was let go of still changes its
    /// directory. A gallery that has left the list is not counted: there is no
    /// download to report the end of its stop with, so followers would never
    /// look again.
    #[must_use]
    pub fn is_stopping(&self) -> bool {
        self.queue
            .locked()
            .stopping
            .iter()
            .any(|(gallery_id, stop)| {
                stop.has_changed().is_ok() && self.library.with_item(*gallery_id, |_| ()).is_some()
            })
    }

    /// Whether nothing runs and nothing waits.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        let queue = self.queue.locked();
        queue.current.is_none() && !queue.starting && !queue.ending && queue.waiting.is_empty()
    }
}

/// Marks the end of a run until it is dropped.
struct Ending<'a>(&'a Manager);

impl<'a> Ending<'a> {
    fn mark(manager: &'a Manager) -> Self {
        manager.queue.locked().ending = true;
        Self(manager)
    }
}

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.0.queue.locked().ending = false;
    }
}

/// Returns once the task behind `stop` has ended.
async fn stopped(mut stop: watch::Receiver<()>) {
    // Nothing is sent: the channel only closes.
    while stop.changed().await.is_ok() {}
}

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Io(std::io::Error::new(std::io::ErrorKind::Interrupted, error)))
}

#[cfg(test)]
mod tests;
