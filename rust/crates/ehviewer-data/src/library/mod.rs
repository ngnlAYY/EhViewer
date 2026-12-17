//! The history and the local favorites.
//!
//! The history keeps one row per gallery at the time of its latest visit and
//! has no size limit. A local favorite row keeps the time it was added.

mod history;

use std::collections::HashMap;
use std::sync::PoisonError;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_storage::library::{self, Gallery, Progress};

use crate::data::Data;
use crate::error::Error;

mod local;

pub use history::HistoryPage;
pub use local::LocalFavoritesPage;

/// The favorite slot of a gallery that is not a favorite.
pub(crate) const NOT_FAVORITED: i32 = -2;
/// The favorite slot of a local favorite.
pub(crate) const LOCAL_FAVORITED: i32 = -1;

/// The stored form of a listed gallery.
pub(crate) fn stored(gallery: &GalleryItemSummary) -> Gallery {
    Gallery {
        gid: gallery.gallery_id,
        token: gallery.token.clone(),
        title: Some(gallery.title.clone()),
        title_jpn: gallery.title_japanese.clone(),
        thumb_key: Some(gallery.thumbnail_key.clone()),
        category: gallery.category,
        posted: Some(gallery.posted.clone()),
        uploader: gallery.uploader.clone(),
        rating: gallery.rating,
        simple_tags: Some(gallery.tags.clone()),
        pages: gallery.page_count,
        simple_language: gallery.language.clone(),
        favorite_slot: gallery.favorite_slot,
    }
}

impl Data {
    /// Records a visit to `gallery` in the history at the current time: the
    /// gallery row is stored or updated, then its history row. The summary
    /// stays available through [`listed`](Self::listed) for the reader.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn record_history(&self, gallery: &GalleryItemSummary) -> Result<(), Error> {
        library::put_history(
            &mut self.database(),
            &stored(gallery),
            self.clock.now_millis(),
        )?;
        self.listed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .put(gallery.gallery_id, gallery.clone());
        Ok(())
    }

    /// The summary of the gallery as it was last recorded in the history, for
    /// a gallery visited since the application started.
    #[must_use]
    pub fn listed(&self, gallery_id: i64) -> Option<GalleryItemSummary> {
        self.listed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&gallery_id)
            .cloned()
    }

    /// The page the reader stopped at in the gallery; `0` when it was not
    /// read.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn read_page(&self, gallery_id: i64) -> Result<i32, Error> {
        Ok(library::progress_page(&self.database(), gallery_id)?)
    }

    /// The saved pages of `gallery_ids`; galleries without a row are omitted.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn read_pages(&self, gallery_ids: &[i64]) -> Result<HashMap<i64, i32>, Error> {
        Ok(library::read_pages(&self.database(), gallery_ids)?)
    }

    /// Stores the page the reader stopped at in the gallery.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn put_read_page(&self, gallery_id: i64, page: i32) -> Result<(), Error> {
        library::put_read_progress(
            &mut self.database(),
            &Progress {
                gid: gallery_id,
                page,
            },
        )?;
        Ok(())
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
        let rows: Vec<Gallery> = galleries.iter().map(stored).collect();
        library::put_local_favorites(&mut self.database(), &rows, || self.clock.now_millis())?;
        Ok(())
    }

    /// Removes the galleries from the local favorites; a gallery row another
    /// table still references stays.
    ///
    /// # Errors
    /// The first error of the database writes; earlier galleries stay removed.
    pub fn remove_local_favorites(&self, gallery_ids: &[i64]) -> Result<(), Error> {
        library::remove_local_favorites(&mut self.database(), gallery_ids)?;
        Ok(())
    }
}
