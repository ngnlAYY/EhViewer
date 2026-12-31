//! The page loader: page states, the preload window, the decoded-image cache
//! and the decodes, over a [`PageSource`] that supplies the page bytes.
//!
//! Every page has a [`Page`] whose status moves through
//! [`PageStatus`](crate::page::PageStatus). A request holds the page for its
//! viewer until the request is cancelled, asks the source to fetch it and
//! plans the preload window with
//! [`plan_reader_schedule`](ehviewer_domain::reader::plan_reader_schedule).
//! A page whose bytes are stored is decoded when the reader needs it: held
//! pages first, then the window around them, while the cache has room. One
//! decode runs per page, [`MemoryPolicy::decode_concurrency`] of them at a
//! time, and a third one when the sources of the pages are small enough for
//! [`MemoryPolicy::third_decode_memory`]; one of a page nobody holds starts
//! only while fewer than two such decodes run.
//! The cache keeps the images of the held pages, and of the others those the
//! reader needs soonest, up to [`MemoryPolicy::cache_size`] bytes. The pixels
//! of a still page go to the [`Renderer`] of [`Config::renderer`] as its
//! decode ends, on the decoder's thread, so a viewer draws the page without
//! copying it.
//!
//! A decode gives the reading rendition of a page. A viewer that draws a page
//! wider than that image asks for the full one with [`PageLoader::sharper`],
//! which neither the cache nor the page's state takes.

mod desk;
mod job;
mod schedule;
mod sharper;
mod timing;

use std::collections::BTreeSet;
use std::io;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use desk::Desk;
pub use ehviewer_domain::reader::ReaderScheduleError;
use ehviewer_domain::reader::{MAX_READER_PAGE_COUNT, MAX_READER_PREFETCH_PAGE_COUNT};
use ehviewer_image::decode::{Decoder, View};
use ehviewer_image::picture::Renderer;
use ehviewer_locks::Locked;
use sharper::Sharper;
use thiserror::Error;
use timing::Waits;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::memory::MemoryPolicy;
use crate::page::{Ledger, Page};

/// Where a loader gets its pages from.
pub trait PageSource: Send + Sync + 'static {
    /// The number of pages; at least one.
    fn page_count(&self) -> usize;

    /// The title the image file names derive from.
    fn title(&self) -> String;

    /// The extension of a page whose bytes are available.
    fn extension(&self, index: usize) -> Option<String>;

    /// Whether the bytes of page `index` are stored, so the page can be
    /// decoded.
    fn stored(&self, index: usize) -> bool;

    /// The bytes of a stored page.
    ///
    /// # Errors
    /// The failure to read the page.
    fn open(&self, index: usize) -> io::Result<Vec<u8>>;

    /// Starts storing the bytes of page `index`; the source calls
    /// [`PageLoader::notify_source_ready`] when they are stored, and
    /// [`PageLoader::notify_failed`] when they cannot be. `force` fetches the
    /// page again, `original` asks for the original image.
    fn fetch(&self, loader: &PageLoader, index: usize, force: bool, original: bool);

    /// Starts storing the bytes of the pages of `pages`, calling
    /// [`PageLoader::notify_source_ready`] for each one stored, and gives up
    /// the pages outside `alive`.
    fn prefetch(&self, loader: &PageLoader, pages: &[usize], alive: &RangeInclusive<usize>);

    /// Writes the bytes of page `index` to `out`; false when the page is not
    /// available or the copy fails.
    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool;

    /// Page `index` is the one on screen: what the source still stores for the
    /// reader is needed by its distance from it.
    fn show(&self, _index: usize) {}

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
    /// How many pages ahead of the current one the loader preloads and
    /// decodes, at most [`MAX_READER_PREFETCH_PAGE_COUNT`].
    pub prefetch_pages: u32,
    /// The cache and decoder limits.
    pub memory: MemoryPolicy,
    /// The decoder of page bytes.
    pub decoder: Arc<dyn Decoder>,
    /// What keeps the pixels of the still pages it takes; without one every
    /// image keeps its own.
    pub renderer: Option<Arc<dyn Renderer>>,
    /// The private directory an archive may spool a compressed container or
    /// the images of a solid stream into; without one it decompresses as it
    /// reads.
    pub spool_directory: Option<PathBuf>,
}

impl Config {
    /// A configuration starting on the first page, preloading five pages,
    /// without a renderer.
    #[must_use]
    pub fn new(memory: MemoryPolicy, decoder: Arc<dyn Decoder>) -> Self {
        Self {
            gallery_id: None,
            start_page: 0,
            prefetch_pages: 5,
            memory,
            decoder,
            renderer: None,
            spool_directory: None,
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

pub(crate) struct Inner {
    source: Box<dyn PageSource>,
    handle: Handle,
    title: String,
    pages: Vec<Page>,
    changes: Arc<Ledger>,
    start_page: AtomicUsize,
    anchored: AtomicBool,
    gallery_id: Option<i64>,
    prefetch_pages: u32,
    policy: MemoryPolicy,
    decoder: Arc<dyn Decoder>,
    renderer: Option<Arc<dyn Renderer>>,
    desk: Mutex<Desk>,
    schedule: Mutex<()>,
    previous: AtomicI64,
    closed: AtomicBool,
    sharper: Sharper,
    /// Locked after the desk, never before it.
    waits: Mutex<Waits>,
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
    /// blocking threads run the decodes.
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
        let start_page = config.start_page.min(count - 1);
        // A stored setting can hold more than the planner accepts.
        let prefetch_pages = config.prefetch_pages.min(MAX_READER_PREFETCH_PAGE_COUNT);
        let window = usize::try_from(prefetch_pages).unwrap_or(usize::MAX);
        let changes = Arc::new(Ledger::new());
        let inner = Arc::new(Inner {
            title: source.title(),
            source: Box::new(source),
            handle: Handle::current(),
            pages: (0..count)
                .map(|index| Page::new(index, Arc::clone(&changes)))
                .collect(),
            changes,
            start_page: AtomicUsize::new(start_page),
            anchored: AtomicBool::new(false),
            gallery_id: config.gallery_id,
            prefetch_pages,
            policy: config.memory,
            decoder: config.decoder,
            renderer: config.renderer,
            desk: Mutex::new(Desk::new(config.memory.cache_size, start_page, window)),
            schedule: Mutex::new(()),
            previous: AtomicI64::new(-1),
            closed: AtomicBool::new(false),
            sharper: Sharper::default(),
            waits: Mutex::default(),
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

    /// A receiver that wakes after the status or the size of any page
    /// changed, whether a viewer asked for the page or the loader decoded it
    /// ahead.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.inner.changes.count.subscribe()
    }

    /// The pages whose status or size changed since the last call, for the one
    /// viewer that follows the loader.
    #[must_use]
    pub fn take_changed(&self) -> BTreeSet<usize> {
        std::mem::take(&mut self.inner.changes.changed.locked())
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

    /// Records the page the reader shows, clamped into the pages: it is the
    /// progress [`PageLoader::close`] reports and the page the decodes and the
    /// cache follow, the move to it being the direction of reading. Until the
    /// first call the page requested last is the shown one.
    pub fn set_start_page(&self, index: usize) {
        let index = index.min(self.size() - 1);
        self.inner.start_page.store(index, Ordering::SeqCst);
        self.inner.anchored.store(true, Ordering::SeqCst);
        self.inner.desk.locked().show(index);
        self.inner.waits.locked().show(index, Instant::now());
        self.inner.source.show(index);
        self.inner.dispatch();
    }

    /// Tells the decoder how the viewer shows pages. The next decodes make
    /// their reading rendition for it; nothing restarts and no cached page is
    /// dropped.
    pub fn set_view(&self, view: View) {
        self.inner.decoder.set_view(view);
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

    /// Stops the loader: no decode starts, the image of a decode that runs is
    /// dropped, every cached image is released and the source closes. Returns
    /// the reading progress to store, for a gallery loader, the first time it
    /// is called.
    #[allow(
        clippy::must_use_candidate,
        reason = "closing is the effect; storing the progress is optional"
    )]
    pub fn close(&self) -> Option<ReadProgress> {
        if self.inner.closed.swap(true, Ordering::SeqCst) {
            return None;
        }
        {
            let mut desk = self.inner.desk.locked();
            let removals = desk.forget_all();
            self.inner.release(removals);
        }
        let waits = self.inner.waits.locked().leave_all(Instant::now());
        for waited in waits {
            log::info!("{waited}");
        }
        self.inner.source.close();
        self.inner.gallery_id.map(|gallery_id| ReadProgress {
            gallery_id,
            page: self.start_page(),
        })
    }
}
