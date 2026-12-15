//! The values a queen reports.

pub use ehviewer_domain::reader_policy::PageState;

use crate::error::{Fatal, PageError};

/// What a queen is used for; a queen holds any number of read references and
/// at most one download reference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Pages are fetched on request and kept in the read cache unless the
    /// gallery has a download directory.
    Read,
    /// Every page is fetched into the download directory.
    Download,
}

/// One observation of a queen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    /// The page count is known.
    Pages {
        /// The number of pages.
        pages: usize,
    },
    /// A failure the user must act on: no page request can succeed until then.
    Fatal(Fatal),
    /// Bytes of a page arrived.
    Download {
        /// The page index.
        index: usize,
        /// The announced body length, when the server gave one.
        content_length: Option<u64>,
        /// The bytes received so far.
        received: u64,
        /// The size of the chunk that just arrived.
        bytes_read: u32,
    },
    /// A page was stored.
    PageSuccess {
        /// The page index.
        index: usize,
        /// The pages stored.
        finished: usize,
        /// The pages stored or failed.
        downloaded: usize,
        /// The number of pages.
        total: usize,
    },
    /// A page failed for good.
    PageFailure {
        /// The page index.
        index: usize,
        /// What the page shows for the failure.
        error: Option<PageError>,
        /// The pages stored.
        finished: usize,
        /// The pages stored or failed.
        downloaded: usize,
        /// The number of pages.
        total: usize,
    },
    /// Every page is stored or failed.
    Finished {
        /// The pages stored.
        finished: usize,
        /// The pages stored or failed.
        downloaded: usize,
        /// The number of pages.
        total: usize,
        /// Whether a page failed.
        failed: bool,
    },
    /// A requested page is stored and can be read.
    PageReady {
        /// The page index.
        index: usize,
    },
}
