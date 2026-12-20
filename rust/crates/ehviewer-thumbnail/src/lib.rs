//! The thumbnail and image loader, independent of any UI toolkit.
//!
//! A [`Thumbnails`](loader::Thumbnails) loader turns a typed
//! [`Request`](request::Request) into a decoded
//! [`Image`](ehviewer_reader::picture::Image) of the reader's picture type:
//!
//! - one load per memory key at a time: requests for the same key wait for the
//!   running one and read its result from the memory cache; dropping the
//!   future cancels the request and hands its turn on;
//! - one fetch per disk key at a time for the requests without a memory key:
//!   the requests of one entry wait for the running fetch and read its answer
//!   from the disk cache;
//! - a downloaded gallery's thumbnail is read from its download directory, and
//!   a fetched one is written there;
//! - the memory cache holds decoded images by size, with a weak tier for
//!   evicted images that are still in use;
//! - the disk cache holds the fetched bytes (and the cacheable failures) under
//!   the request's disk key;
//! - the network fetch goes through the engine's transport with the site's
//!   cookies, within the client's request timeout;
//! - decoding is the reader's: still images, animated GIF and WebP, the
//!   hardware or software residency as data and the optional border crop.
//!
//! Crossfade, clipping and drawing belong to the UI; the request and the
//! result carry their parameters as data.
//!
//! - [`request`]: [`Request`](request::Request) and its parameters.
//! - [`loader`]: [`Thumbnails`](loader::Thumbnails), its services and result.
//! - [`memory`]: the memory cache budget.
//! - [`downloaded`]: the port to the download directories.
//! - [`error`]: [`Error`](error::Error) and the failed result.
//! - [`prefetch`]: the prefetch windows of the lists and the preview grid.

pub mod downloaded;
pub mod error;
pub mod loader;
pub mod memory;
pub mod prefetch;
pub mod request;

mod disk;
mod fetch;
mod flight;
mod locks;
