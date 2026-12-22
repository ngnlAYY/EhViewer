//! The thumbnail and image loader, independent of any UI toolkit.
//!
//! A [`Thumbnails`](loader::Thumbnails) loader turns a typed
//! [`Request`](request::Request) into a decoded
//! [`Image`](ehviewer_reader::picture::Image) of the reader's picture type:
//!
//! - one fetch per disk key at a time: the requests of one entry wait for the
//!   running fetch and read its answer from the disk cache; dropping the
//!   future cancels the request and hands its turn on;
//! - a downloaded gallery's thumbnail is read from its download directory, and
//!   a fetched one is written there;
//! - the disk cache holds the fetched bytes (and the cacheable failures) under
//!   the request's disk key;
//! - the network fetch goes through the engine's transport with the site's
//!   cookies, within the client's request timeout;
//! - decoding is the reader's: still images, animated GIF and WebP.
//!
//! Decoded images are not kept here: the UI caches them within
//! [`MemoryBudget`](memory::MemoryBudget). Crossfade, clipping and drawing
//! belong to the UI too; the request carries the clip as data.
//!
//! [`request`] has the typed [`Request`](request::Request), [`loader`] the
//! [`Thumbnails`](loader::Thumbnails) with their services, [`memory`] the size of
//! the UI's image cache, [`downloaded`] the port to the download directories,
//! [`error`] the [`Error`](error::Error) and [`prefetch`] the prefetch windows of
//! the lists and the preview grid.

pub mod downloaded;
pub mod error;
pub mod loader;
pub mod memory;
pub mod prefetch;
pub mod request;

mod disk;
mod fetch;
mod flight;
