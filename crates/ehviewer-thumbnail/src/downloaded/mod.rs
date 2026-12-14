//! The port to the download directories, for the thumbnail of a downloaded
//! gallery.
//!
//! A gallery with a download directory keeps its thumbnail there as
//! `thumb.<extension of the key>`. The loader reads that file when it exists;
//! otherwise it fetches the thumbnail and, when the directory exists, copies
//! the cached bytes to the file. A `thumb.jpg` beside a thumbnail file of
//! another name is deleted once that file is in place.

use std::io;
use std::sync::Arc;

use ehviewer_domain::thumbnail_flow::file_suffix;
use ehviewer_spider::Directory;

use crate::error::Error;

/// The thumbnail file deleted once a file named by the key's extension is in
/// place.
pub(crate) const OLD_NAME: &str = "thumb.jpg";

/// The downloaded galleries as the thumbnail loader needs them.
pub trait Galleries: Send + Sync {
    /// The download directory called `dirname`; `None` when it does not exist.
    ///
    /// # Errors
    /// Any failure to look the directory up.
    fn directory(&self, dirname: &str) -> io::Result<Option<Arc<dyn Directory>>>;

    /// Stores `key` as the thumbnail key of the download of gallery `gid`.
    ///
    /// # Errors
    /// Any failure to store the key.
    fn record_thumb_key(&self, gid: i64, key: &str) -> io::Result<()>;
}

/// The name of the thumbnail file of `key`.
///
/// # Errors
/// [`Error::NoExtension`] when the key has no extension.
pub(crate) fn file_name(key: &str) -> Result<String, Error> {
    file_suffix(key)
        .map(|suffix| format!("thumb.{suffix}"))
        .ok_or(Error::NoExtension)
}

#[cfg(test)]
mod tests;
