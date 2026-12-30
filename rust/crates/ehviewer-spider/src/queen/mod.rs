//! The queen of one gallery: its page states, the queue of page requests and
//! the workers that fetch them.

mod cancel;
mod fetch;
mod job;
mod lifecycle;
mod reuse;
mod tokens;
mod workers;

use std::collections::HashMap;
use std::io;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use ehviewer_domain::reader_policy::{
    PageCompletion, PageNotification, PageTransition, page_transition,
};
use ehviewer_domain::spider_info::SpiderInfo;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{OnceCell, Semaphore, watch};
use tokio::time::Instant;

use ehviewer_net::gallery::GallerySite;

use job::Job;
use workers::Workers;

use crate::config::{Config, Services, Source};
use crate::den::{Den, PageImage};
use crate::error::{Error, PageError};
use crate::event::{Event, Mode, PageState};
use crate::gallery::Gallery;
use ehviewer_locks::Locked;

/// How many waiting jobs look at once whether their page is stored.
const STORED_CHECKS: usize = 4;

/// Why the page count could not be resolved.
#[derive(Clone, Debug)]
enum Unprepared {
    NoPages,
    Storage(io::ErrorKind, String),
}

impl Unprepared {
    fn error(&self) -> Error {
        match self {
            Self::NoPages => Error::NoPages,
            Self::Storage(kind, message) => Error::Storage(io::Error::new(*kind, message.clone())),
        }
    }
}

/// Which pages the workers fetch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fetching {
    /// The requested pages; no download reference was ever held.
    Requests,
    /// Every page, while a download reference is held.
    Everything,
    /// The requested pages again, after every page was wanted.
    RequestsAfterDownload,
}

pub(crate) struct Core {
    states: Vec<PageState>,
    finished: usize,
    downloaded: usize,
    read_refs: u32,
    download_refs: u32,
    /// Whether the last mode update put the queen in download mode.
    download_mode: bool,
    /// A queen that ever fetched every page leaves a `ComicInfo.xml` when it
    /// stops.
    fetching: Fetching,
    jobs: HashMap<usize, Job>,
    completed: bool,
    /// Whether the queen is stopping or stopped; no job starts after that.
    stopped: bool,
}

/// The page fetcher of one gallery.
///
/// A queen resolves its page count when it is created; pages are fetched
/// when they are requested, preloaded or, in download mode, all at once.
pub struct Queen {
    services: Services,
    /// The settings at the queen's creation, see [`Queen::new`].
    config: Config,
    source: Source,
    gallery: Mutex<Gallery>,
    den: Arc<Den>,
    earlier: reuse::Earlier,
    core: Mutex<Core>,
    info: Mutex<Option<SpiderInfo>>,
    listeners: Mutex<Vec<UnboundedSender<Event>>>,
    ready: OnceCell<Result<usize, Unprepared>>,
    workers: Workers,
    /// Bounds the looks for stored pages of the jobs that wait for a worker.
    checks: Arc<Semaphore>,
    /// Serialises the token and cache checks of page jobs that have a worker.
    p_token_lock: tokio::sync::Mutex<()>,
    /// The show key the pages share, and the lock of the reads that set it.
    show_key: tokio::sync::Mutex<Option<String>>,
    last_request: Mutex<Instant>,
    update_lock: tokio::sync::Mutex<()>,
    /// Whether the queen has stopped: nothing of it writes any more.
    ended: watch::Sender<bool>,
    /// The runtime the queen was created in; its page jobs run there, so a
    /// request may come from any thread.
    runtime: Handle,
}

impl Queen {
    /// A queen for `gallery` whose workers, delay, multi-page viewer flag and
    /// clocks are `source()` at its creation; the image kind, the transfer speed
    /// level and the site are read from `source` for every page job, transfer and
    /// request.
    ///
    /// Must be called inside a Tokio runtime.
    #[must_use]
    pub fn new(services: Services, source: Source, gallery: Gallery) -> Arc<Self> {
        let config = source();
        let den = Arc::new(Den::new(
            gallery.summary.gallery_id,
            Arc::clone(&services.downloads),
            Arc::clone(&services.image_cache),
        ));
        let queen = Arc::new(Self {
            workers: Workers::new(config.threads.max(1)),
            checks: Arc::new(Semaphore::new(STORED_CHECKS)),
            services,
            config,
            source,
            gallery: Mutex::new(gallery),
            den,
            earlier: reuse::Earlier::default(),
            core: Mutex::new(Core {
                states: Vec::new(),
                finished: 0,
                downloaded: 0,
                read_refs: 0,
                download_refs: 0,
                download_mode: false,
                fetching: Fetching::Requests,
                jobs: HashMap::new(),
                completed: false,
                stopped: false,
            }),
            info: Mutex::new(None),
            listeners: Mutex::new(Vec::new()),
            ready: OnceCell::new(),
            p_token_lock: tokio::sync::Mutex::new(()),
            show_key: tokio::sync::Mutex::new(None),
            last_request: Mutex::new(Instant::now()),
            runtime: Handle::current(),
            update_lock: tokio::sync::Mutex::new(()),
            ended: watch::Sender::new(false),
        });
        let preparing = Arc::clone(&queen);
        queen.runtime.spawn(async move {
            // The outcome is read through `await_ready`.
            let _ = preparing.await_ready().await;
        });
        queen
    }

    /// The gallery with the page count the queen resolved.
    #[must_use]
    pub fn gallery(&self) -> Gallery {
        self.gallery.locked().clone()
    }

    fn live(&self) -> Config {
        (self.source)()
    }

    fn site(&self) -> GallerySite {
        self.live().site
    }

    fn identity(&self) -> (i64, String) {
        let gallery = self.gallery.locked();
        (gallery.summary.gallery_id, gallery.summary.token.clone())
    }

    /// A channel of the events from now on; it ends when the receiver is
    /// dropped.
    #[must_use]
    pub fn subscribe(&self) -> UnboundedReceiver<Event> {
        let (sender, receiver) = unbounded_channel();
        self.listeners.locked().push(sender);
        receiver
    }

    fn notify(&self, event: &Event) {
        self.listeners
            .locked()
            .retain(|listener| listener.send(event.clone()).is_ok());
    }

    /// Waits until the page count is resolved and returns it.
    ///
    /// # Errors
    /// [`Error::NoPages`] when no source gives a usable count, and
    /// [`Error::Storage`] when the download directory cannot be looked up.
    pub async fn await_ready(&self) -> Result<usize, Error> {
        match self.ready.get_or_init(|| self.prepare()).await {
            Ok(pages) => Ok(*pages),
            Err(unprepared) => Err(unprepared.error()),
        }
    }

    /// The number of pages; zero until the count is resolved.
    #[must_use]
    pub fn size(&self) -> usize {
        self.core.locked().states.len()
    }

    /// The state of a page; pages outside the gallery are not requested.
    #[must_use]
    pub fn page_state(&self, index: usize) -> PageState {
        self.core
            .locked()
            .states
            .get(index)
            .copied()
            .unwrap_or(PageState::None)
    }

    fn check_index(core: &Core, index: usize) -> Result<(), Error> {
        if core.states.is_empty() {
            return Err(Error::NotReady);
        }
        if index >= core.states.len() {
            return Err(Error::PageOutOfRange {
                index,
                pages: core.states.len(),
            });
        }
        Ok(())
    }

    /// Sets a page's state and the counters that follow it; the returned
    /// transition says what there is to report.
    fn record_state(core: &mut Core, index: usize, state: PageState) -> PageTransition {
        let count = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
        let plan = page_transition(
            count(core.states.len()),
            count(core.finished),
            count(core.downloaded),
            core.states[index],
            state,
        )
        .expect("the counters follow the page states");
        core.states[index] = state;
        core.finished = usize::try_from(plan.finished).unwrap_or_default();
        core.downloaded = usize::try_from(plan.downloaded).unwrap_or_default();
        plan
    }

    /// Records a page's new state for the job of `cancel` and reports it,
    /// unless another job has taken its place.
    ///
    /// A page whose state is terminal is counted once, so the counters stay
    /// consistent however pages are retried; the last page to finish starts
    /// the completion.
    pub(crate) fn update_page_state(
        &self,
        index: usize,
        state: PageState,
        error: Option<PageError>,
        cancel: &cancel::Cancel,
    ) {
        self.update_page_state_if(index, state, error, |core| !core.superseded(index, cancel));
    }

    /// [`Queen::update_page_state`] when `holds` is true under the lock of the
    /// states; whether it was.
    fn update_page_state_if(
        &self,
        index: usize,
        state: PageState,
        error: Option<PageError>,
        holds: impl FnOnce(&Core) -> bool,
    ) -> bool {
        let mut events = Vec::new();
        {
            let mut core = self.core.locked();
            if !holds(&core) {
                return false;
            }
            let plan = Self::record_state(&mut core, index, state);
            let total = core.states.len();
            let (finished, downloaded) = (core.finished, core.downloaded);
            match plan.notification {
                PageNotification::Failure => events.push(Event::PageFailure {
                    index,
                    error,
                    finished,
                    downloaded,
                    total,
                }),
                PageNotification::Success => events.push(Event::PageSuccess {
                    index,
                    finished,
                    downloaded,
                    total,
                }),
                PageNotification::None => {}
            }
            let failed = match plan.completion {
                PageCompletion::None => None,
                PageCompletion::Archive => Some(false),
                PageCompletion::Failure => Some(true),
            };
            // A gallery that finished cleanly reports it once.
            if let Some(failed) = failed
                && (failed || !core.completed)
            {
                core.completed |= !failed;
                events.push(Event::Finished {
                    finished,
                    downloaded,
                    total,
                    failed,
                });
            }
        }
        for event in events {
            self.notify(&event);
        }
        true
    }

    /// Requests start their own jobs again once nothing downloads.
    fn leave_download_mode(core: &mut Core) {
        core.download_mode = false;
        if core.fetching == Fetching::Everything {
            core.fetching = Fetching::RequestsAfterDownload;
        }
    }

    /// Fetches the pages of `pages` that are not stored, in that order, and
    /// cancels the fetches of pages outside `alive`. Does nothing in download
    /// mode, where every page is fetched anyway.
    ///
    /// # Errors
    /// [`Error::NotReady`] and [`Error::PageOutOfRange`].
    pub fn preload(
        self: &Arc<Self>,
        pages: &[usize],
        alive: &RangeInclusive<usize>,
    ) -> Result<(), Error> {
        let mut core = self.core.locked();
        for &index in pages {
            Self::check_index(&core, index)?;
        }
        self.update_jobs(&mut core, pages, alive);
        Ok(())
    }

    /// The stored page: in read mode the read cache first, then the
    /// download directory.
    ///
    /// # Errors
    /// [`io::ErrorKind::NotFound`] when the page is not stored, or any
    /// failure to read it.
    pub fn page_image(&self, index: usize) -> io::Result<PageImage> {
        self.den.page_image(index)
    }

    /// The extension of a stored page.
    #[must_use]
    pub fn extension(&self, index: usize) -> Option<String> {
        (self.page_state(index) == PageState::Finished)
            .then(|| self.den.extension(index))
            .flatten()
    }

    /// Writes a stored page to `out`; false when the page is not stored or the
    /// copy fails.
    pub fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        self.page_state(index) == PageState::Finished && self.den.save_to(index, out)
    }

    pub(crate) fn acquire(&self, mode: Mode) -> Result<(), Error> {
        let mut core = self.core.locked();
        match mode {
            Mode::Read => core.read_refs += 1,
            Mode::Download if core.download_refs == 0 => core.download_refs += 1,
            Mode::Download => return Err(Error::DownloadHeld),
        }
        Ok(())
    }

    /// Gives a reference back; the result tells whether none are left.
    pub(crate) fn release(&self, mode: Mode) -> Result<bool, Error> {
        let mut core = self.core.locked();
        let refs = match mode {
            Mode::Read => &mut core.read_refs,
            Mode::Download => &mut core.download_refs,
        };
        *refs = refs.checked_sub(1).ok_or(Error::NotHeld)?;
        if core.read_refs == 0 {
            self.workers.forget_reader();
        }
        Ok(core.read_refs == 0 && core.download_refs == 0)
    }

    /// Applies the references: the download directory is made and every page is
    /// fetched while a download reference is held.
    pub(crate) async fn update_mode(self: &Arc<Self>) {
        if self.await_ready().await.is_err() {
            return;
        }
        let _serial = self.update_lock.lock().await;
        let mode = if self.core.locked().download_refs > 0 {
            Mode::Download
        } else {
            Mode::Read
        };
        let den = Arc::clone(&self.den);
        let summary = self.gallery().summary;
        match blocking(move || den.set_mode(mode, &summary)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) | Err(error) => {
                log::warn!("mode not applied: {error}");
                // A download that cannot start ends here; one that already
                // runs keeps its jobs.
                if mode == Mode::Download && !self.core.locked().download_mode {
                    self.notify(&Event::Finished {
                        finished: 0,
                        downloaded: 0,
                        total: self.size(),
                        failed: true,
                    });
                }
                return;
            }
        }
        let into_download = mode == Mode::Download;
        // A download given up during the call is not started: the release has
        // its own update waiting.
        if into_download && self.core.locked().download_refs == 0 {
            return;
        }
        let changes = into_download != self.core.locked().download_mode;
        if changes {
            // A new run looks for the pages of earlier versions again.
            self.earlier.forget();
        }
        if into_download && changes {
            let mut core = self.core.locked();
            let Core { states, jobs, .. } = &mut *core;
            for (index, state) in states.iter_mut().enumerate() {
                // Such a job may record nothing more, so it cannot stand for
                // the download's fetch of the page.
                if matches!(state, PageState::Finished | PageState::Failed)
                    && let Some(job) = jobs.get(&index)
                {
                    job.cancel(cancel::Reason::ForceRetry);
                }
                if *state != PageState::Downloading {
                    *state = PageState::None;
                }
            }
            core.finished = 0;
            core.downloaded = 0;
            // A download that starts again reports its completion again.
            core.completed = false;
            drop(core);
            self.enter_download_mode();
        }
        let mut core = self.core.locked();
        if into_download {
            core.download_mode = true;
        } else {
            Self::leave_download_mode(&mut core);
        }
    }
}

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| io::Error::new(io::ErrorKind::Interrupted, error))
}

#[cfg(test)]
mod tests;
