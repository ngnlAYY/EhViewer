//! The spider's view of the library: where a gallery is downloaded and who
//! its artists are.

use std::io;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::file_rules;
use ehviewer_spider::{Directory, Downloads, StoredPages};
use ehviewer_storage::downloads::{self, Dirname};

use super::{Library, artist_rows};
use crate::error::Error;
use crate::event::Event;
use crate::update::StoredVersions;
use ehviewer_domain::gallery_rules::suitable_title;

impl Library {
    /// The directory name of a gallery: the stored one, or else
    /// `<gid>-<title>` made safe for FAT, which is then stored.
    pub(crate) fn dirname(&self, gallery: &GalleryItemSummary) -> Result<String, Error> {
        let gid = gallery.gallery_id;
        if let Some(name) = self.stored_dirname(gid)? {
            return Ok(name);
        }
        let dirname = self.new_dirname(gallery)?;
        self.write(|database| {
            downloads::put_dirname(
                database,
                &Dirname {
                    gid,
                    dirname: dirname.clone(),
                },
            )
        })?;
        // The listed download knows its directory, so it is read and removed.
        if let Some(item) = self.lists().get_mut(gid) {
            item.dirname = Some(dirname.clone());
        }
        Ok(dirname)
    }

    fn stored_dirname(&self, gid: i64) -> Result<Option<String>, Error> {
        let listed = self.lists().get(gid).and_then(|item| item.dirname.clone());
        if listed.is_some() {
            return Ok(listed);
        }
        let stored = self.write(|database| downloads::dirname(database, gid))?;
        Ok(stored.map(|row| row.dirname))
    }

    fn new_dirname(&self, gallery: &GalleryItemSummary) -> Result<String, Error> {
        let prefer_japanese = self
            .settings()
            .is_ok_and(|settings| settings.japanese_title);
        let title = suitable_title(
            Some(&gallery.title),
            gallery.title_japanese.as_deref(),
            prefer_japanese,
        );
        Ok(file_rules::sanitize(&format!(
            "{}-{title}",
            gallery.gallery_id
        ))?)
    }

    /// Shows `slot` as the favorite slot of the download of `gallery_id`, which
    /// the favorites have stored, and reports the download changed. A gallery
    /// that is not in the list changes nothing.
    pub fn set_favorite_slot(&self, gallery_id: i64, slot: i32) {
        let changed = self.lists().get_mut(gallery_id).map(|item| {
            item.gallery.favorite_slot = slot;
            Arc::new(item.clone())
        });
        if let Some(item) = changed {
            self.emit(&Event::Changed(item));
        }
    }

    /// Stores `key` as the thumbnail key of the download of `gallery_id`: in
    /// the gallery row first, then in the list.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] when the gallery is not in the list, and the
    /// error of the database write.
    pub fn set_thumbnail_key(&self, gallery_id: i64, key: &str) -> Result<(), Error> {
        // The lists stay locked over the write, so the row is not put back to a
        // page count that another change of the download has replaced.
        let mut lists = self.lists();
        let item = lists.get_mut(gallery_id).ok_or(Error::InvalidInput)?;
        let mut gallery = item.gallery.clone();
        gallery.thumb_key = Some(key.to_owned());
        self.write(|database| {
            ehviewer_storage::library::put_gallery_keeping_favorite(database, &gallery)
        })?;
        item.gallery = gallery;
        Ok(())
    }
}

impl Downloads for Library {
    /// A name is stored only for a directory that may be created: the import
    /// takes a stored name without a download for one the user removed. A
    /// directory that is being removed is found only with `create`.
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        let removing = || !create && self.removing_files(gallery.gallery_id);
        if removing() {
            return Ok(None);
        }
        let dirname = if create {
            self.dirname(gallery)
        } else {
            match self.stored_dirname(gallery.gallery_id) {
                Ok(None) => self.new_dirname(gallery),
                Ok(Some(name)) => Ok(name),
                Err(error) => Err(error),
            }
        }
        .map_err(io::Error::other)?;
        let directory = self.location.directory(&dirname, create)?;
        // A removal that began during the lookup told no queen of this one.
        Ok(directory.filter(|_| !removing()))
    }

    fn earlier_pages(&self, gallery: &GalleryItemSummary) -> Option<Arc<dyn StoredPages>> {
        let (versions, info_cache) = self.lineage(gallery.gallery_id)?;
        let stored = StoredVersions::open(self, &versions, info_cache.as_ref());
        (!stored.is_empty()).then(|| Arc::new(stored) as Arc<dyn StoredPages>)
    }

    fn artists_written(&self, gid: i64, artists: &[String]) {
        // The lists stay locked over the write, so the copy that is announced
        // holds every change made before it.
        let mut lists = self.lists();
        let Some(item) = lists.get_mut(gid) else {
            return;
        };
        item.artists = artists.to_vec();
        let item = Arc::new(item.clone());
        let rows = artist_rows(gid, artists);
        if let Err(error) =
            self.write(|database| downloads::put_download_artists(database, gid, &rows))
        {
            log::warn!("artists not stored: {error}");
        }
        drop(lists);
        self.emit(&Event::Changed(item));
    }
}
