//! The download records in the `EhDatabase`: directory names and artists.

use std::io;
use std::sync::Mutex;

use ehviewer_storage::downloads::{self, Artist, Dirname};
use ehviewer_storage::writer::Writer;

use crate::documents::{DownloadRecords, locked};

/// [`DownloadRecords`] over the writable connection of the `EhDatabase`.
pub struct DatabaseRecords {
    writer: Mutex<Writer>,
}

impl DatabaseRecords {
    /// Records through `writer`, which holds the current schema of the
    /// `EhDatabase`.
    #[must_use]
    pub const fn new(writer: Writer) -> Self {
        Self {
            writer: Mutex::new(writer),
        }
    }
}

impl DownloadRecords for DatabaseRecords {
    fn dirname(&self, gid: i64) -> io::Result<Option<String>> {
        let writer = locked(&self.writer);
        Ok(downloads::dirname(&writer, gid)
            .map_err(io::Error::other)?
            .map(|row| row.dirname))
    }

    fn put_dirname(&self, gid: i64, dirname: &str) -> io::Result<()> {
        let dirname = Dirname {
            gid,
            dirname: dirname.to_owned(),
        };
        downloads::put_dirname(&mut locked(&self.writer), &dirname).map_err(io::Error::other)
    }

    fn put_artists(&self, gid: i64, artists: &[String]) -> io::Result<()> {
        let artists: Vec<Artist> = artists
            .iter()
            .map(|artist| Artist {
                gid,
                artist: artist.clone(),
            })
            .collect();
        downloads::put_download_artists(&mut locked(&self.writer), gid, &artists)
            .map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests;
