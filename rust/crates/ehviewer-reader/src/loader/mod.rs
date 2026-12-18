//! The page loader: page states, the preload window, the decoded-image cache
//! and the decode jobs, over a [`PageSource`] that supplies the page bytes.
//!
//! Every page has a [`Page`] whose status moves through
//! [`PageStatus`](crate::page::PageStatus). A request resets the page, asks the source to fetch it
//! and plans the preload window with
//! [`plan_reader_schedule`](ehviewer_domain::reader::plan_reader_schedule). When the source
//! reports the bytes ready, a decode job decodes them (at most
//! [`MemoryPolicy::decode_concurrency`] at a time, one per page) and puts the
//! image in the cache, which keeps [`MemoryPolicy::cache_size`] bytes of
//! decoded pages, those nearest the page decoded last, and releases evicted
//! images.

mod job;
mod schedule;

use std::collections::HashMap;
use std::io;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use ehviewer_domain::reader::MAX_READER_PAGE_COUNT;
pub use ehviewer_domain::reader::ReaderScheduleError;
use thiserror::Error;
use tokio::runtime::Handle;
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

use crate::decode::Decoder;
use crate::locks::Locked;
use crate::memory::{MemoryPolicy, PageCache};
use crate::page::Page;

/// Where a loader gets its pages from.
pub trait PageSource: Send + Sync + 'static {
    /// The number of pages; at least one.
    fn page_count(&self) -> usize;

    /// The title the image file names derive from.
    fn title(&self) -> String;

    /// The extension of a page whose bytes are available.
    fn extension(&self, index: usize) -> Option<String>;

    /// The bytes of a page that was reported ready.
    ///
    /// # Errors
    /// The failure to read the page.
    fn open(&self, index: usize) -> io::Result<Vec<u8>>;

    /// Starts making page `index` available; the source calls
    /// [`PageLoader::notify_source_ready`] when it is, and
    /// [`PageLoader::notify_failed`] when it cannot be. `force` fetches the
    /// page again, `original` asks for the original image.
    fn fetch(&self, loader: &PageLoader, index: usize, force: bool, original: bool);

    /// Makes the bytes of the pages of `pages` available and starts decoding
    /// them, and gives up the pages outside `alive`.
    fn prefetch(&self, loader: &PageLoader, pages: &[usize], alive: &RangeInclusive<usize>);

    /// Writes the bytes of page `index` to `out`; false when the page is not
    /// available or the copy fails.
    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool;

    /// Called once with the finished loader, before any request.
    fn attach(&self, _loader: &PageLoader) {}

    /// Called once when the loader closes.
    fn close(&self) {}
}

/// What a loader is built with.
#[derive(Clone, Debug)]
pub struct Config {
    /// The gallery whose reading progress the loader reports on close.
    pub gallery_id: Option<i64>,
    /// The page the reader opens on; clamped into the pages.
    pub start_page: usize,
    /// How many pages ahead of the current one the loader preloads.
    pub prefetch_pages: u32,
    /// The cache and decoder limits.
    pub memory: MemoryPolicy,
    /// The decoder of page bytes.
    pub decoder: Arc<dyn Decoder>,
}

impl Config {
    /// A configuration starting on the first page, preloading five pages.
    #[must_use]
    pub fn new(memory: MemoryPolicy, decoder: Arc<dyn Decoder>) -> Self {
        Self {
            gallery_id: None,
            start_page: 0,
            prefetch_pages: 5,
            memory,
            decoder,
        }
    }
}

/// Why a loader cannot be built.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum Error {
    /// The source has no pages.
    #[error("the gallery has no pages")]
    NoPages,
    /// The source has more pages than the reader supports.
    #[error("{0} pages are more than the reader supports")]
    TooManyPages(usize),
}

/// The page a reader stopped on, for the caller to store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadProgress {
    /// The gallery that was read.
    pub gallery_id: i64,
    /// The zero-based page.
    pub page: usize,
}

/// A running decode job of one page.
struct Job {
    id: u64,
    handle: JoinHandle<()>,
}

pub(crate) struct Inner {
    source: Box<dyn PageSource>,
    handle: Handle,
    title: String,
    pages: Vec<Page>,
    start_page: AtomicUsize,
    anchor: AtomicUsize,
    anchored: AtomicBool,
    gallery_id: Option<i64>,
    prefetch_pages: u32,
    policy: MemoryPolicy,
    decoder: Arc<dyn Decoder>,
    cache: Mutex<PageCache>,
    schedule: Mutex<()>,
    previous: AtomicI64,
    jobs: Mutex<HashMap<usize, Job>>,
    next_job: AtomicU64,
    index_locks: Mutex<HashMap<usize, Arc<tokio::sync::Mutex<()>>>>,
    permits: Arc<Semaphore>,
    closed: AtomicBool,
}

/// The pages of one gallery or archive and what loads them. Clones share the
/// loader.
#[derive(Clone)]
pub struct PageLoader {
    inner: Arc<Inner>,
}

/// A loader that does not keep itself alive.
#[derive(Clone)]
pub struct WeakPageLoader(Weak<Inner>);

impl WeakPageLoader {
    /// The loader, unless every strong handle is gone.
    #[must_use]
    pub fn upgrade(&self) -> Option<PageLoader> {
        self.0.upgrade().map(|inner| PageLoader { inner })
    }
}

impl PageLoader {
    /// A loader over `source`. Must be called inside a Tokio runtime, whose
    /// workers run the decode jobs.
    ///
    /// # Errors
    /// [`enum@Error`] for a source without pages or with too many.
    pub fn new(source: impl PageSource, config: Config) -> Result<Self, Error> {
        let count = source.page_count();
        if count == 0 {
            return Err(Error::NoPages);
        }
        if count > MAX_READER_PAGE_COUNT {
            return Err(Error::TooManyPages(count));
        }
        let inner = Arc::new(Inner {
            title: source.title(),
            source: Box::new(source),
            handle: Handle::current(),
            pages: (0..count).map(Page::new).collect(),
            start_page: AtomicUsize::new(config.start_page.min(count - 1)),
            anchor: AtomicUsize::new(config.start_page.min(count - 1)),
            anchored: AtomicBool::new(false),
            gallery_id: config.gallery_id,
            prefetch_pages: config.prefetch_pages,
            policy: config.memory,
            decoder: config.decoder,
            cache: Mutex::new(PageCache::new(config.memory.cache_size)),
            schedule: Mutex::new(()),
            previous: AtomicI64::new(-1),
            jobs: Mutex::new(HashMap::new()),
            next_job: AtomicU64::new(0),
            index_locks: Mutex::new(HashMap::new()),
            permits: Arc::new(Semaphore::new(config.memory.decode_concurrency)),
            closed: AtomicBool::new(false),
        });
        let loader = Self { inner };
        loader.inner.source.attach(&loader);
        Ok(loader)
    }

    /// A handle that does not keep the loader alive.
    #[must_use]
    pub fn downgrade(&self) -> WeakPageLoader {
        WeakPageLoader(Arc::downgrade(&self.inner))
    }

    /// The number of pages.
    #[must_use]
    pub fn size(&self) -> usize {
        self.inner.pages.len()
    }

    /// The pages in order.
    #[must_use]
    pub fn pages(&self) -> &[Page] {
        &self.inner.pages
    }

    /// Starts decoding a page whose bytes were stored by the preload window;
    /// pages outside the window wait to be requested.
    pub(crate) fn notify_preloaded(&self, index: usize) {
        if index >= self.size() {
            return;
        }
        let anchor = self
            .inner
            .anchor
            .load(Ordering::SeqCst)
            .min(self.size() - 1);
        let count = usize::try_from(self.inner.prefetch_pages).unwrap_or(usize::MAX);
        let distance = anchor.abs_diff(index);
        if distance == 0 || distance > count {
            return;
        }
        self.notify_source_ready(index);
    }

    /// The title image file names derive from.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.inner.title
    }

    /// The page the reader opens on.
    #[must_use]
    pub fn start_page(&self) -> usize {
        self.inner.start_page.load(Ordering::SeqCst)
    }

    /// Records the page the reader is on, clamped into the pages; it is the
    /// progress [`PageLoader::close`] reports.
    pub fn set_start_page(&self, index: usize) {
        let index = index.min(self.size() - 1);
        self.inner.start_page.store(index, Ordering::SeqCst);
        self.inner.anchor.store(index, Ordering::SeqCst);
        self.inner.anchored.store(true, Ordering::SeqCst);
    }

    /// The sanitized file name of page `index`: the title, the page number
    /// and the lowercase extension; `None` while the page's extension is
    /// unknown.
    #[must_use]
    pub fn image_filename(&self, index: usize) -> Option<String> {
        let extension = self.inner.source.extension(index)?.to_lowercase();
        let name = format!("{} - {}.{extension}", self.inner.title, index + 1);
        ehviewer_domain::file_rules::sanitize(&name).ok()
    }

    /// Writes the bytes of page `index` to `out`; false when the page is not
    /// available or the copy fails.
    pub fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        index < self.size() && self.inner.source.save(index, out)
    }

    /// Stops the loader: cancels the decode jobs, releases every cached image
    /// and closes the source. Returns the reading progress to store, for a
    /// gallery loader, the first time it is called.
    #[allow(
        clippy::must_use_candidate,
        reason = "closing is the effect; storing the progress is optional"
    )]
    pub fn close(&self) -> Option<ReadProgress> {
        if self.inner.closed.swap(true, Ordering::SeqCst) {
            return None;
        }
        for (_, job) in self.inner.jobs.locked().drain() {
            job.handle.abort();
        }
        let removals = self.inner.cache.locked().clear();
        self.inner.release(removals);
        self.inner.source.close();
        self.inner.gallery_id.map(|gallery_id| ReadProgress {
            gallery_id,
            page: self.start_page(),
        })
    }
}
