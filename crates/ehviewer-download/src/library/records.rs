//! The spider's view of the library: where a gallery is downloaded and who
//! its artists are.

use std::io;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::file_rules;
use ehviewer_spider::{Directory, Downloads};
use ehviewer_storage::downloads::{self, Artist, Dirname};

use super::Library;
use crate::error::Error;
use crate::item::suitable_title;
use crate::locks::Locked;

impl Library {
    /// The directory name of a gallery: the stored one, or else
    /// `<gid>-<title>` made safe for FAT, which is then stored.
    pub(crate) fn dirname(&self, gallery: &GalleryItemSummary) -> Result<String, Error> {
        let gid = gallery.gallery_id;
        let listed = self
            .lists()
            .items
            .iter()
            .find(|item| item.gid() == gid)
            .and_then(|item| item.dirname.clone());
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
        let known = {
            let mut lists = self.lists();
            lists
                .items
                .iter_mut()
                .find(|item| item.gid() == gid)
                .map(|item| item.artists = artists.to_vec())
                .is_some()
        };
        if !known {
            return;
        }
        let rows: Vec<Artist> = artists
            .iter()
            .map(|artist| Artist {
                gid,
                artist: artist.clone(),
            })
            .collect();
        if let Err(error) =
            self.write(|database| downloads::put_download_artists(database, gid, &rows))
        {
            log::warn!("artists not stored: {error}");
        }
    }
}
