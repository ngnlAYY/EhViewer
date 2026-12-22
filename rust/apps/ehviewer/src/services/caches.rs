//! The disk caches of the services. Each scans its directory when it opens, so
//! they open beside each other.

use std::io;
use std::panic::resume_unwind;
use std::thread::{self, ScopedJoinHandle};

use ehviewer_spider::storage::DiskCache;

use super::{Error, Layout};

/// The most bytes the thumbnail cache holds.
const THUMB_CACHE_BYTES: u64 = 80 * 1024 * 1024;

/// The open caches.
pub(super) struct Caches {
    /// The pages being read.
    pub images: DiskCache,
    /// The metadata files of those pages.
    pub info: DiskCache,
    /// The thumbnails.
    pub thumbs: DiskCache,
}

/// Opens the caches below `layout`; the read cache holds `read_cache_mib`.
///
/// # Errors
/// [`Error::Cache`] of the first of the images, information and thumbnail
/// caches whose directory cannot be created or scanned.
pub(super) fn open(layout: &Layout, read_cache_mib: i32) -> Result<Caches, Error> {
    let (images, info, thumbs) = thread::scope(|scope| {
        let info = scope.spawn(|| DiskCache::info(&layout.info_cache));
        let thumbs = scope.spawn(|| DiskCache::new(&layout.thumb_cache, THUMB_CACHE_BYTES));
        let images = DiskCache::images(&layout.image_cache, read_cache_mib);
        (images, joined(info), joined(thumbs))
    });
    let failed = |error: io::Error| Error::Cache(error.kind());
    Ok(Caches {
        images: images.map_err(failed)?,
        info: info.map_err(failed)?,
        thumbs: thumbs.map_err(failed)?,
    })
}

/// What `thread` returned; its panic continues on this thread.
fn joined<T>(thread: ScopedJoinHandle<'_, T>) -> T {
    thread.join().unwrap_or_else(|panic| resume_unwind(panic))
}

#[cfg(test)]
mod tests;
