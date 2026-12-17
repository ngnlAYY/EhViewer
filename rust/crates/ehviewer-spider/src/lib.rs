//! The spider: the per-gallery page fetcher the reader and the downloads share.
//!
//! A [`Queen`] serves one gallery. It resolves the page tokens of the gallery
//! (stored metadata, the multi-page viewer, preview pages), asks the site for
//! each page's image, downloads it with a low-speed watchdog and stores it:
//! in the gallery's download directory, or in the read cache when the gallery is
//! only being read. Page requests run on a bounded number of workers in the
//! order they were made; every state change is an [`Event`] the caller
//! observes through a channel.
//!
//! - [`config`]: [`Config`] and [`Services`], what a queen is built from.
//! - [`gallery`]: [`Gallery`], the gallery facts the spider reads and refreshes.
//! - [`event`]: [`Event`] and [`Mode`].
//! - [`error`]: [`Error`] and [`Fatal`].
//! - [`storage`]: the [`Directory`], [`BlobCache`] and [`Downloads`] traits
//!   and their host (`std::fs`) implementations.
//! - [`queen`]: [`Queen`], the queue and its workers.
//! - [`registry`]: [`Registry`], one queen per gallery with reference counts.

pub mod config;
pub mod error;
pub mod event;
pub mod gallery;
pub mod queen;
pub mod registry;
pub mod storage;

mod comic;
mod den;
mod hex;
mod info;
mod locks;
mod speed;
#[cfg(test)]
mod testing;

pub use config::{Config, Services, Source, Timing};
pub use den::PageImage;
pub use error::{Error, Fatal, PageError};
pub use event::{Event, Mode};
pub use gallery::Gallery;
pub use queen::Queen;
pub use registry::Registry;
pub use storage::{Blob, BlobCache, Directory, Downloads, ReadSeek};
