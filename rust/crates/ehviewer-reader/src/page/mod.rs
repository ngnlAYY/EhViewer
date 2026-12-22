//! Pages and their states.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_domain::reader::ReaderPageState;
use ehviewer_spider::PageError;
use tokio::sync::watch;

use crate::picture::{Image, Size};
use ehviewer_locks::Locked;

/// The least a loading page's download progress moves before it is published
/// again, so a download told chunk by chunk changes the status a bounded
/// number of times.
const PROGRESS_STEP: f32 = 0.05;

/// Where the pages of one loader record their changes.
#[derive(Debug)]
pub(crate) struct Ledger {
    /// How many changes the pages have made.
    pub(crate) count: watch::Sender<u64>,
    /// The pages that changed since they were last taken.
    pub(crate) changed: Mutex<BTreeSet<usize>>,
}

impl Ledger {
    pub(crate) fn new() -> Self {
        Self {
            count: watch::Sender::new(0),
            changed: Mutex::new(BTreeSet::new()),
        }
    }
}

/// What a page is doing.
#[derive(Clone, Debug)]
pub enum PageStatus {
    /// Nothing is loading; the page may be requested or preloaded.
    Wait,
    /// The page is downloading or decoding.
    Loading {
        /// The fraction of the download received, from zero to one.
        progress: f32,
    },
    /// The page is decoded.
    Ready(Arc<Image>),
    /// The page failed; the error is what the reader shows, localized by its
    /// catalog key when it has one.
    Failed(Option<PageError>),
}

impl PageStatus {
    /// The state the scheduler plans with.
    #[must_use]
    pub fn schedule_state(&self) -> ReaderPageState {
        match self {
            Self::Wait => ReaderPageState::Queued,
            Self::Loading { .. } => ReaderPageState::Loading,
            Self::Ready(_) => ReaderPageState::Ready,
            Self::Failed(_) => ReaderPageState::Error,
        }
    }
}

/// One page of the gallery or archive.
#[derive(Debug)]
pub struct Page {
    index: usize,
    status: watch::Sender<PageStatus>,
    size: Mutex<Option<Size>>,
    bytes: AtomicUsize,
    changes: Arc<Ledger>,
}

impl Page {
    /// Page `index`, which records each change of its status or size in
    /// `changes`.
    pub(crate) fn new(index: usize, changes: Arc<Ledger>) -> Self {
        Self {
            index,
            status: watch::Sender::new(PageStatus::Wait),
            size: Mutex::new(None),
            bytes: AtomicUsize::new(0),
            changes,
        }
    }

    /// Changes the status as `change` says and counts the change it reports.
    ///
    /// The change is counted before the status is let go, so whoever sees the
    /// new status finds the page among the changed ones, and whoever the count
    /// wakes waits for the new status.
    fn publish(&self, change: impl FnOnce(&mut PageStatus) -> bool) -> bool {
        self.status.send_if_modified(|status| {
            let changed = change(status);
            if changed {
                self.count();
            }
            changed
        })
    }

    fn count(&self) {
        // Recorded first, so whoever the count wakes finds the page.
        self.changes.changed.locked().insert(self.index);
        self.changes.count.send_modify(|changes| *changes += 1);
    }

    /// The zero-based position of the page.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// The current status.
    #[must_use]
    pub fn status(&self) -> PageStatus {
        self.status.borrow().clone()
    }

    /// The state the scheduler plans with, read without copying the status.
    pub(crate) fn schedule_state(&self) -> ReaderPageState {
        self.status.borrow().schedule_state()
    }

    /// The size of the page's image as it was last decoded, or `None` before
    /// the first decode. It outlives the image, so a viewer lays the page out
    /// at its real size while the pixels are away.
    #[must_use]
    pub fn size(&self) -> Option<Size> {
        *self.size.locked()
    }

    /// A receiver that observes every later status.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<PageStatus> {
        self.status.subscribe()
    }

    pub(crate) fn reset(&self) {
        self.publish(|status| {
            let waited = matches!(status, PageStatus::Wait);
            *status = PageStatus::Wait;
            !waited
        });
    }

    /// Sends a failed page back to waiting.
    pub(crate) fn reset_if_failed(&self) {
        self.publish(|status| {
            let failed = matches!(status, PageStatus::Failed(_));
            if failed {
                *status = PageStatus::Wait;
            }
            failed
        });
    }

    /// Sends the page back to waiting when it shows `image`, and reports
    /// whether it did; a page that shows another image or none is left alone.
    pub(crate) fn reset_if_showing(&self, image: &Arc<Image>) -> bool {
        self.publish(|status| {
            let showing = matches!(status, PageStatus::Ready(shown) if Arc::ptr_eq(shown, image));
            if showing {
                *status = PageStatus::Wait;
            }
            showing
        })
    }

    /// Sets the download progress, starting the loading state when the page
    /// was in another state. A loading page takes the new fraction once it is
    /// a step from the one it shows or the download is complete.
    pub(crate) fn progress(&self, fraction: f32) {
        self.publish(|status| {
            if let PageStatus::Loading { progress } = status
                && (fraction - *progress).abs() < PROGRESS_STEP
                && (fraction < 1.0 || *progress >= 1.0)
            {
                return false;
            }
            *status = PageStatus::Loading { progress: fraction };
            true
        });
    }

    /// The bytes the page's image took when it was last decoded; zero before
    /// the first decode.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }

    /// Records the size and the bytes of `image`, which the page does not
    /// show.
    pub(crate) fn measured(&self, image: &Image) {
        let size = Some(image.size());
        let resized = std::mem::replace(&mut *self.size.locked(), size) != size;
        self.bytes.store(
            usize::try_from(image.allocation_size()).unwrap_or(usize::MAX),
            Ordering::Relaxed,
        );
        if resized {
            self.count();
        }
    }

    /// Shows `image`; a page that already shows it stays as it is.
    pub(crate) fn ready(&self, image: Arc<Image>) {
        self.measured(&image);
        self.publish(|status| {
            let shown = matches!(status, PageStatus::Ready(shown) if Arc::ptr_eq(shown, &image));
            if !shown {
                *status = PageStatus::Ready(image);
            }
            !shown
        });
    }

    pub(crate) fn failed(&self, error: Option<PageError>) {
        self.publish(|status| {
            *status = PageStatus::Failed(error);
            true
        });
    }
}
