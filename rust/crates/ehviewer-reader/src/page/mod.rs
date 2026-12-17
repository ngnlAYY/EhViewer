//! Pages and their states.

use std::sync::Arc;

use ehviewer_domain::reader::ReaderPageState;
use ehviewer_spider::PageError;
use tokio::sync::watch;

use crate::picture::Image;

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
    /// catalog key when it has one. A page whose request was cancelled fails
    /// without an error.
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
}

impl Page {
    pub(crate) fn new(index: usize) -> Self {
        Self {
            index,
            status: watch::Sender::new(PageStatus::Wait),
        }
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

    /// A receiver that observes every later status.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<PageStatus> {
        self.status.subscribe()
    }

    pub(crate) fn reset(&self) {
        self.status.send_replace(PageStatus::Wait);
    }

    /// Sends the page back to waiting when it shows `image`, and reports
    /// whether it did; a page that shows another image or none is left alone.
    pub(crate) fn reset_if_showing(&self, image: &Arc<Image>) -> bool {
        self.status.send_if_modified(|status| {
            let showing = matches!(status, PageStatus::Ready(shown) if Arc::ptr_eq(shown, image));
            if showing {
                *status = PageStatus::Wait;
            }
            showing
        })
    }

    /// Sets the download progress, starting the loading state when the page
    /// was in another state.
    pub(crate) fn progress(&self, fraction: f32) {
        self.status.send_modify(|status| {
            *status = PageStatus::Loading { progress: fraction };
        });
    }

    pub(crate) fn ready(&self, image: Arc<Image>) {
        self.status.send_replace(PageStatus::Ready(image));
    }

    pub(crate) fn failed(&self, error: Option<PageError>) {
        self.status.send_replace(PageStatus::Failed(error));
    }
}
