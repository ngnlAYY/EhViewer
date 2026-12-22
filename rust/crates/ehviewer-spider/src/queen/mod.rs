//! The queen of one gallery: its page states, the queue of page requests and
//! the workers that fetch them.

mod cancel;
mod fetch;
mod job;
mod lifecycle;
mod tokens;

use std::collections::HashMap;
use std::io;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use ehviewer_domain::reader_policy::{PageCompletion, PageNotification, page_transition};
use ehviewer_domain::spider_info::SpiderInfo;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{OnceCell, Semaphore, watch};
use tokio::time::Instant;

use ehviewer_net::gallery::GallerySite;

use job::Job;

use crate::config::{Config, Services, Source};
use crate::den::{Den, PageImage};
use crate::error::{Error, PageError};
use crate::event::{Event, Mode, PageState};
use crate::gallery::Gallery;
use ehviewer_locks::Locked;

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

/// The mutable state of a queen.
pub(crate) struct Core {
    states: Vec<PageState>,
    finished: usize,
    downloaded: usize,
    read_refs: u32,
    download_refs: u32,
    /// Whether the last mode update put the queen in download mode.
    download_mode: bool,
    /// What the workers fetch. A queen that ever fetched every page leaves a
    /// `ComicInfo.xml` when it stops.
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
    /// The settings of the queen's creation: workers, delay, multi-page
    /// viewer flag and clocks stay as they were then.
    config: Config,
    /// The settings as stored now, read per page job, transfer and request.
    source: Source,
    gallery: Mutex<Gallery>,
    den: Arc<Den>,
    core: Mutex<Core>,
    info: Mutex<Option<SpiderInfo>>,
    listeners: Mutex<Vec<UnboundedSender<Event>>>,
    ready: OnceCell<Result<usize, Unprepared>>,
    semaphore: Semaphore,
    /// Serialises the token and cache checks of page jobs, in request order.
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
    /// A queen for `gallery` whose workers, delay and multi-page viewer flag
    /// are `source()` at its creation; the image kind, the transfer speed
    /// level and the site are read from `source` for every page job,
    /// transfer and request.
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
            semaphore: Semaphore::new(config.threads.max(1)),
            services,
            config,
            source,
            gallery: Mutex::new(gallery),
            den,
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

    /// The settings as stored now.
    fn live(&self) -> Config {
        (self.source)()
    }

    /// The gallery site as stored now.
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

    /// Records a page's new state and reports it.
    ///
    /// A page whose state is terminal is counted once, so the counters stay
    /// consistent however pages are retried; the last page to finish starts
    /// the completion.
    pub(crate) fn update_page_state(
        &self,
        index: usize,
        state: PageState,
        error: Option<PageError>,
    ) {
        let mut events = Vec::new();
        {
            let mut core = self.core.locked();
            let count = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
            let total = core.states.len();
            let plan = page_transition(
                count(total),
                count(core.finished),
                count(core.downloaded),
                core.states[index],
                state,
            )
            .expect("the counters follow the page states");
            core.states[index] = state;
            core.finished = usize::try_from(plan.finished).unwrap_or_default();
            core.downloaded = usize::try_from(plan.downloaded).unwrap_or_default();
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
    }

    /// Requests page `index`. A stored page is announced as ready; otherwise
    /// the page is fetched and announced when it is stored. `force` fetches a
    /// stored or failed page again, replacing a running fetch; `original`
    /// asks for the original image.
    ///
    /// # Errors
    /// [`Error::NotReady`] before the page count is resolved and
    /// [`Error::PageOutOfRange`].
    pub fn request(
        self: &Arc<Self>,
        index: usize,
        force: bool,
        original: bool,
    ) -> Result<(), Error> {
        let state = {
            let core = self.core.locked();
            Self::check_index(&core, index)?;
            core.states[index]
        };
        if (force && state == PageState::Finished) || state == PageState::Failed {
            self.update_page_state(index, PageState::None, None);
        }
        self.launch(index, force, original)
    }

    fn launch(self: &Arc<Self>, index: usize, force: bool, original: bool) -> Result<(), Error> {
        let finished = {
            let mut core = self.core.locked();
            Self::check_index(&core, index)?;
            if !force && core.states[index] == PageState::Finished {
                drop(core);
                self.notify(&Event::PageReady { index });
                return Ok(());
            }
            if core.fetching != Fetching::Everything {
                self.launch_job(&mut core, index, force, original);
            }
            core.jobs.get(&index).map(Job::finished)
        };
        let queen = Arc::clone(self);
        self.runtime.spawn(async move {
            if let Some(finished) = finished {
                job::wait(finished).await;
            }
            if queen.page_state(index) == PageState::Finished {
                queen.notify(&Event::PageReady { index });
            }
        });
        Ok(())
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

    /// Takes a reference; a queen has any number of read references and one
    /// download reference.
    ///
    /// # Errors
    /// [`Error::DownloadHeld`] for a second download reference.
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
    ///
    /// # Errors
    /// [`Error::NotHeld`] when the queen holds no such reference.
    pub(crate) fn release(&self, mode: Mode) -> Result<bool, Error> {
        let mut core = self.core.locked();
        let refs = match mode {
            Mode::Read => &mut core.read_refs,
            Mode::Download => &mut core.download_refs,
        };
        *refs = refs.checked_sub(1).ok_or(Error::NotHeld)?;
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
        if into_download && !self.core.locked().download_mode {
            let mut core = self.core.locked();
            for state in &mut core.states {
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
        core.download_mode = into_download;
        // Requests start their own jobs again once nothing downloads.
        if !into_download && core.fetching == Fetching::Everything {
            core.fetching = Fetching::RequestsAfterDownload;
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
