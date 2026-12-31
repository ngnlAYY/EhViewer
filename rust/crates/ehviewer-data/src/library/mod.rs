//! The history and the local favorites.
//!
//! The history keeps one row per gallery at the time of its latest visit and
//! has no size limit. A local favorite row keeps the time it was added.

mod history;

use std::collections::HashMap;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_locks::Locked;
use ehviewer_storage::library::{self, Gallery, Progress};
use tokio::sync::broadcast;

use crate::data::Data;
use crate::error::Error;

mod local;

pub use history::HistoryPage;
pub use local::LocalFavoritesPage;

fn version_keys(rows: Vec<(i64, String)>) -> Vec<VersionKey> {
    rows.into_iter()
        .map(|(gallery_id, token)| VersionKey { gallery_id, token })
        .collect()
}

impl Data {
    /// Records a visit to `gallery` in the history at the current time: the
    /// gallery row is stored or updated, then its history row, and the summary
    /// is kept for [`listed`](Self::listed).
    ///
    /// # Errors
    /// The error of the database write.
    pub fn record_history(&self, gallery: &GalleryItemSummary) -> Result<(), Error> {
        library::put_history(
            &mut self.database(),
            &Gallery::from(gallery),
            self.clock.now_millis(),
        )?;
        self.note_listed(gallery);
        Ok(())
    }

    /// Keeps the summary of `gallery` for [`listed`](Self::listed), ahead of a
    /// visit that is recorded later.
    pub fn note_listed(&self, gallery: &GalleryItemSummary) {
        self.listed
            .locked()
            .put(gallery.gallery_id, gallery.clone());
    }

    /// The summary of the gallery as it was last noted or recorded in the
    /// history, while it is one of the 25 summaries kept in memory.
    #[must_use]
    pub fn listed(&self, gallery_id: i64) -> Option<GalleryItemSummary> {
        self.listed.locked().get(&gallery_id).cloned()
    }

    /// The summary the database keeps of the gallery, such as one the history
    /// names, whether or not it was visited since the application started.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn stored_summary(&self, gallery_id: i64) -> Result<Option<GalleryItemSummary>, Error> {
        let stored = library::gallery(&self.database(), gallery_id)?;
        Ok(stored.map(GalleryItemSummary::from))
    }

    /// The page the reader stopped at in the gallery, noted or stored; `0`
    /// when it was not read.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn read_page(&self, gallery_id: i64) -> Result<i32, Error> {
        if let Some(page) = self.noted_page(gallery_id) {
            return Ok(page);
        }
        Ok(library::progress_page(&self.database(), gallery_id)?)
    }

    /// The noted or stored pages of `gallery_ids`; galleries that were not
    /// read are omitted.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn read_pages(&self, gallery_ids: &[i64]) -> Result<HashMap<i64, i32>, Error> {
        // The guard keeps a noted page from being stored between the reads.
        let database = self.database();
        let mut pages = library::read_pages(&database, gallery_ids)?;
        let noted = self.noted.locked();
        for gallery_id in gallery_ids {
            if let Some(page) = noted.get(gallery_id) {
                pages.insert(*gallery_id, *page);
            }
        }
        Ok(pages)
    }

    /// Notes the page the reader stopped at in the gallery without touching the
    /// database: every read sees it from now on, and
    /// [`store_noted_page`](Self::store_noted_page) stores it.
    pub fn note_read_page(&self, gallery_id: i64, page: i32) {
        self.noted.locked().insert(gallery_id, page);
    }

    /// Stores the page noted for the gallery; does nothing when an earlier call
    /// has stored it. A page that cannot be stored is forgotten.
    ///
    /// # Errors
    /// The error of the database write, such as for a gallery without a row.
    pub fn store_noted_page(&self, gallery_id: i64) -> Result<(), Error> {
        let mut database = self.database();
        // Read under the database guard, so the latest page is written last.
        let Some(page) = self.noted_page(gallery_id) else {
            return Ok(());
        };
        let stored = library::put_read_progress(
            &mut database,
            &Progress {
                gid: gallery_id,
                page,
            },
        );
        // A page noted during the write stays for its own call.
        self.noted
            .locked()
            .retain(|gid, noted| (*gid, *noted) != (gallery_id, page));
        stored?;
        // Sent under the database guard, so the events follow the order of the
        // writes. No receiver means no screen waits for the position.
        let _ = self.reads.send((gallery_id, page));
        Ok(())
    }

    /// Stores the page the reader stopped at in the gallery.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn put_read_page(&self, gallery_id: i64, page: i32) -> Result<(), Error> {
        self.note_read_page(gallery_id, page);
        self.store_noted_page(gallery_id)
    }

    fn noted_page(&self, gallery_id: i64) -> Option<i32> {
        self.noted.locked().get(&gallery_id).copied()
    }

    /// Stores `page` as the reading position of a gallery that has none, in one
    /// step, so a position stored meanwhile stays; subscribers get the position
    /// the gallery then has.
    ///
    /// # Errors
    /// The error of the database write, such as for a gallery without a row,
    /// or of the read.
    pub fn adopt_read_page(&self, gallery_id: i64, page: i32) -> Result<(), Error> {
        let mut database = self.database();
        library::insert_or_ignore_progress(
            &mut database,
            &[Progress {
                gid: gallery_id,
                page,
            }],
        )?;
        let stored = library::progress_page(&database, gallery_id)?;
        let page = self.noted_page(gallery_id).unwrap_or(stored);
        // Sent under the database guard, as in `store_noted_page`.
        let _ = self.reads.send((gallery_id, page));
        Ok(())
    }

    /// The identifier and token of every gallery of the history, newest visit
    /// first.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn history_versions(&self) -> Result<Vec<VersionKey>, Error> {
        Ok(version_keys(library::history_keys(&self.database())?))
    }

    /// The identifier and token of every local favorite, newest first.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn local_favorite_versions(&self) -> Result<Vec<VersionKey>, Error> {
        Ok(version_keys(library::local_favorite_keys(
            &self.database(),
        )?))
    }

    /// Subscribes to the reading positions stored from now on, as
    /// `(gallery, page)`.
    #[must_use]
    pub fn read_events(&self) -> broadcast::Receiver<(i64, i32)> {
        self.reads.subscribe()
    }

    /// Whether the gallery is a local favorite.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn is_local_favorite(&self, gallery_id: i64) -> Result<bool, Error> {
        Ok(library::is_local_favorite(&self.database(), gallery_id)?)
    }

    /// Adds the galleries to the local favorites, each at the current time,
    /// with the favorite slot each shows.
    ///
    /// # Errors
    /// The first error of the database writes; earlier galleries stay added.
    pub fn add_local_favorites(&self, galleries: &[GalleryItemSummary]) -> Result<(), Error> {
        let rows: Vec<Gallery> = galleries.iter().map(Gallery::from).collect();
        library::put_local_favorites(&mut self.database(), &rows, || self.clock.now_millis())?;
        Ok(())
    }
}
