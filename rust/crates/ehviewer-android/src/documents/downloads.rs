//! Download directories of galleries under one root document.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::file_rules;
use ehviewer_spider::storage::{Directory, Downloads};

use super::subdirectories::Subdirectories;
use super::{DocumentDirectory, DocumentStore, locked};

/// The records a download keeps in the database.
pub trait DownloadRecords: Send + Sync {
    /// The directory name stored for a gallery.
    ///
    /// # Errors
    /// Any failure to read.
    fn dirname(&self, gid: i64) -> io::Result<Option<String>>;

    /// Stores the directory name of a gallery, replacing an earlier one.
    ///
    /// # Errors
    /// Any failure to write.
    fn put_dirname(&self, gid: i64, dirname: &str) -> io::Result<()>;

    /// Replaces the artists of a gallery; an empty list keeps the stored ones.
    ///
    /// # Errors
    /// Any failure to write.
    fn put_artists(&self, gid: i64, artists: &[String]) -> io::Result<()>;
}

/// Download directories under a root directory document.
///
/// A gallery's directory is named by the stored directory name, else
/// `<gid>-<title>` with the title made safe for FAT. The name is stored
/// through [`DownloadRecords`] once its directory exists, so a gallery finds
/// the same directory after a restart whatever its title says then. The
/// directory opened for a gallery is used again while its document exists, and
/// the directories a listing of the root saw are remembered, so opening one
/// lists the root only when the name is new or its directory has gone.
pub struct DocumentDownloads<S, R> {
    directories: Subdirectories<S>,
    records: Arc<R>,
    open: Mutex<HashMap<i64, Arc<DocumentDirectory<S>>>>,
}

impl<S: DocumentStore, R: DownloadRecords> DocumentDownloads<S, R> {
    /// Download directories under the directory document `root` of `store`.
    #[must_use]
    pub fn new(store: Arc<S>, root: impl Into<String>, records: Arc<R>) -> Self {
        Self {
            directories: Subdirectories::new(store, root.into()),
            records,
            open: Mutex::default(),
        }
    }

    /// The directory opened for the gallery `gid`, unless its document has gone.
    fn opened(&self, gid: i64) -> Option<Arc<DocumentDirectory<S>>> {
        let directory = locked(&self.open).get(&gid).cloned()?;
        if directory.is_there() {
            return Some(directory);
        }
        locked(&self.open).remove(&gid);
        None
    }

    fn open_directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<DocumentDirectory<S>>>> {
        let gid = gallery.gallery_id;
        if let Some(directory) = self.opened(gid) {
            return Ok(Some(directory));
        }
        let stored = self.records.dirname(gid)?;
        let dirname = match &stored {
            Some(name) => name.clone(),
            None => file_rules::sanitize(&format!("{gid}-{}", gallery.title))
                .expect("a name that starts with the gallery id is not empty"),
        };
        let id = match self.directories.find(&dirname)? {
            Some(id) => id,
            None if create => self.directories.create(&dirname)?,
            None => return Ok(None),
        };
        if stored.is_none() {
            self.records.put_dirname(gid, &dirname)?;
        }
        let directory = Arc::new(DocumentDirectory::new(
            Arc::clone(self.directories.store()),
            id,
        ));
        locked(&self.open).insert(gid, Arc::clone(&directory));
        Ok(Some(directory))
    }
}

impl<S: DocumentStore + 'static, R: DownloadRecords> Downloads for DocumentDownloads<S, R> {
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        Ok(self
            .open_directory(gallery, create)?
            .map(|directory| directory as Arc<dyn Directory>))
    }

    fn artists_written(&self, gid: i64, artists: &[String]) {
        if let Err(error) = self.records.put_artists(gid, artists) {
            log::error!("artist records of gallery {gid}: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
