//! The spider's view of the library: where a gallery is downloaded and who
//! its artists are.

use std::io;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::file_rules;
use ehviewer_spider::{Directory, Downloads};
use ehviewer_storage::downloads::{self, Dirname};

use super::{Library, artist_rows};
use crate::error::Error;
use crate::event::Event;
use ehviewer_domain::gallery_rules::suitable_title;
use ehviewer_locks::Locked;

impl Library {
    /// The directory name of a gallery: the stored one, or else
    /// `<gid>-<title>` made safe for FAT, which is then stored.
    pub(crate) fn dirname(&self, gallery: &GalleryItemSummary) -> Result<String, Error> {
        let gid = gallery.gallery_id;
        let listed = self.lists().get(gid).and_then(|item| item.dirname.clone());
        if let Some(name) = listed {
            return Ok(name);
        }
        let prefer_japanese = self
            .settings()
            .is_ok_and(|settings| settings.japanese_title);
        let title = suitable_title(
            Some(&gallery.title),
            gallery.title_japanese.as_deref(),
            prefer_japanese,
        );
        let mut database = self.database.locked();
        if let Some(stored) = downloads::dirname(&database, gid)? {
            return Ok(stored.dirname);
        }
        let name = file_rules::sanitize(&format!("{gid}-{title}"))?;
        downloads::put_dirname(
            &mut database,
            &Dirname {
                gid,
                dirname: name.clone(),
            },
        )?;
        Ok(name)
    }
}

impl Library {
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
        let mut gallery = self
            .lists()
            .get(gallery_id)
            .map(|item| item.gallery.clone())
            .ok_or(Error::InvalidInput)?;
        gallery.thumb_key = Some(key.to_owned());
        self.write(|database| {
            ehviewer_storage::library::put_gallery_keeping_favorite(database, &gallery)
        })?;
        if let Some(item) = self.lists().get_mut(gallery_id) {
            item.gallery.thumb_key = Some(key.to_owned());
        }
        Ok(())
    }
}

impl Downloads for Library {
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        let dirname = self.dirname(gallery).map_err(io::Error::other)?;
        self.location.directory(&dirname, create)
    }

    fn artists_written(&self, gid: i64, artists: &[String]) {
        let item = {
            let mut lists = self.lists();
            lists.get_mut(gid).map(|item| {
                item.artists = artists.to_vec();
                Arc::new(item.clone())
            })
        };
        let Some(item) = item else {
            return;
        };
        let rows = artist_rows(gid, artists);
        if let Err(error) =
            self.write(|database| downloads::put_download_artists(database, gid, &rows))
        {
            log::warn!("artists not stored: {error}");
        }
        self.emit(&Event::Changed(item));
    }
}
