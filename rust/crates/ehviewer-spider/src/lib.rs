//! The spider: the per-gallery page fetcher the reader and the downloads share.
//!
//! A [`Queen`] serves one gallery. It resolves the page tokens of the gallery
//! (stored metadata, the multi-page viewer, preview pages), asks the site for
//! each page's image, downloads it with a low-speed watchdog and stores it:
//! in the gallery's download directory, or in the read cache when the gallery is
//! only being read. A download copies the pages that an earlier version of the
//! gallery has stored instead of fetching them. Page requests run on a bounded number of workers in the
//! order they were made; every state change is an [`Event`] the caller
//! observes through a channel.

pub mod config;
pub mod error;
pub mod event;
pub mod gallery;
pub mod page_tokens;
pub mod queen;
pub mod registry;
pub mod storage;

mod comic;
mod den;
mod hex;
mod info;
#[cfg(test)]
mod testing;

pub use config::{Config, Services, Source, Timing};
pub use den::PageImage;
pub use error::{Error, Fatal, PageError};
pub use event::{Event, Mode};
pub use gallery::Gallery;
pub use info::stored_tokens;
pub use queen::Queen;
pub use registry::Registry;
pub use storage::{
    Blob, BlobCache, Directory, Downloads, ReadSeek, StoredPage, StoredPages, copy_stored_page,
    holds_page, replace_file,
};
