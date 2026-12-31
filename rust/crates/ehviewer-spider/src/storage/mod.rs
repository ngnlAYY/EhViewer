//! The storage the spider needs, as traits, and its host implementations.
//!
//! [`Directory`] is one flat directory of files, [`BlobCache`] a bounded cache
//! of named blobs with a short tag, and [`Downloads`] finds the download
//! directory of a gallery and the [`StoredPages`] of its earlier versions. [`HostDirectory`] and [`HostDownloads`] implement the
//! traits over plain paths, and [`DiskCache`] is the blob cache.

mod disk_cache;
mod host;
mod stored;

use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;

pub use disk_cache::DiskCache;
pub use host::{HostDirectory, HostDownloads};
pub use stored::{StoredPage, StoredPages, copy_stored_page, holds_page};

/// The end of the name of a file that is still being written.
pub(crate) const TEMP_SUFFIX: &str = ".tmp";

/// Writes `data` as the file `name` through a temporary file, so that a write
/// that stops part way leaves no half-written file of that name, and the file
/// that was there stays.
///
/// # Errors
/// The error of the write or of the rename.
pub fn replace_file(dir: &dyn Directory, name: &str, data: &[u8]) -> io::Result<()> {
    let temp = format!("{name}{TEMP_SUFFIX}");
    let written = dir
        .write_file(&temp, data)
        .and_then(|()| dir.rename(&temp, name));
    if written.is_err()
        && let Err(left) = dir.delete(&temp)
    {
        log::warn!("temporary file {temp} not removed: {left}");
    }
    written
}

/// A file that can be read and repositioned.
pub trait ReadSeek: Read + Seek + Send {}

impl<T: Read + Seek + Send> ReadSeek for T {}

/// One flat directory of files, addressed by name.
pub trait Directory: Send + Sync {
    /// The names of the files in the directory.
    ///
    /// # Errors
    /// Any failure to list.
    fn names(&self) -> io::Result<Vec<String>>;

    /// Whether a file of that name exists.
    ///
    /// # Errors
    /// Any failure to look.
    fn exists(&self, name: &str) -> io::Result<bool>;

    /// Opens an existing file for reading.
    ///
    /// # Errors
    /// [`io::ErrorKind::NotFound`] when there is no such file, or any other
    /// failure to open.
    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>>;

    /// Opens an existing file for reading with random access.
    ///
    /// # Errors
    /// [`io::ErrorKind::NotFound`] when there is no such file, or any other
    /// failure to open.
    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>>;

    /// The file itself, when the directory is made of plain files; `None`
    /// when only a stream of it can be opened.
    ///
    /// # Errors
    /// [`io::ErrorKind::NotFound`] when there is no such file, or any other
    /// failure to open.
    fn open_file(&self, _name: &str) -> io::Result<Option<File>> {
        Ok(None)
    }

    /// Flushes a written file to the device, so that it outlasts a power
    /// loss. A directory that offers only a stream of it has nothing to flush,
    /// and neither has a file that does not support flushing, such as one a
    /// provider serves through a proxy descriptor.
    ///
    /// # Errors
    /// Those of [`Directory::open_file`], and any failure to flush a file that
    /// supports it.
    fn sync(&self, name: &str) -> io::Result<()> {
        let Some(file) = self.open_file(name)? else {
            return Ok(());
        };
        match file.sync_all() {
            // `EINVAL` and `EOPNOTSUPP`: there is no flush to ask for.
            Err(error)
                if !matches!(
                    error.kind(),
                    io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
                ) =>
            {
                Err(error)
            }
            _ => Ok(()),
        }
    }

    /// Creates a file, or truncates an existing one, for writing.
    ///
    /// # Errors
    /// Any failure to create.
    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>>;

    /// Renames a file within the directory, replacing a file of the new name.
    ///
    /// # Errors
    /// [`io::ErrorKind::NotFound`] when `from` does not exist, or any other
    /// failure to rename.
    fn rename(&self, from: &str, to: &str) -> io::Result<()>;

    /// Deletes a file; a name that does not exist is not an error.
    ///
    /// # Errors
    /// Any failure to delete.
    fn delete(&self, name: &str) -> io::Result<()>;

    /// Reads a whole file.
    ///
    /// # Errors
    /// Those of [`Directory::open`], and any failure to read.
    fn read_file(&self, name: &str) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        self.open(name)?.read_to_end(&mut data)?;
        Ok(data)
    }

    /// Writes a whole file, replacing the one of that name.
    ///
    /// # Errors
    /// Those of [`Directory::create`], and any failure to write.
    fn write_file(&self, name: &str, data: &[u8]) -> io::Result<()> {
        let mut writer = self.create(name)?;
        writer.write_all(data)?;
        writer.flush()
    }
}

/// A cached blob.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Blob {
    /// The tag stored with the blob; the file extension of an image.
    pub tag: String,
    /// The bytes.
    pub data: Vec<u8>,
}

/// A bounded cache of blobs; it drops the least recently used entries when it
/// grows past its limit.
pub trait BlobCache: Send + Sync {
    /// Whether the key is cached.
    fn contains(&self, key: &str) -> bool;

    /// Reads the blob of `key` and marks it recently used.
    ///
    /// # Errors
    /// Any failure to read an entry that exists.
    fn read(&self, key: &str) -> io::Result<Option<Blob>>;

    /// The tag of the blob of `key`, marking it recently used; `None` when
    /// there is no readable entry.
    fn tag(&self, key: &str) -> Option<String> {
        self.read(key).ok().flatten().map(|blob| blob.tag)
    }

    /// Stores a blob, replacing the entry of `key`.
    ///
    /// # Errors
    /// Any failure to store.
    fn write(&self, key: &str, tag: &str, data: &[u8]) -> io::Result<()>;

    /// Replaces the blob of `key`, with `tag`, by what `change` makes of the
    /// stored one, which is `None` when there is no readable entry. Updates of
    /// a cache take turns, so none of them loses what another stored.
    ///
    /// # Errors
    /// Any failure to store.
    fn update(
        &self,
        key: &str,
        tag: &str,
        change: &mut dyn FnMut(Option<Blob>) -> Vec<u8>,
    ) -> io::Result<()>;

    /// Removes the entry of `key`; the result tells whether there was one.
    fn remove(&self, key: &str) -> bool;
}

/// Where galleries are downloaded.
pub trait Downloads: Send + Sync {
    /// The download directory of a gallery. With `create`, a missing directory
    /// is made; otherwise a missing one is `None`.
    ///
    /// # Errors
    /// Any failure to look up or create the directory.
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>>;

    /// The pages that earlier versions of the gallery have stored; `None` when
    /// no earlier version has a download. It is asked once per download run,
    /// on a blocking thread.
    fn earlier_pages(&self, _gallery: &GalleryItemSummary) -> Option<Arc<dyn StoredPages>> {
        None
    }

    /// Called after `ComicInfo.xml` was written, with the artists it lists.
    fn artists_written(&self, gid: i64, artists: &[String]);
}
