//! The history as pages and its deletions.

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::library::database_search_query;
use ehviewer_storage::library::{self, Gallery};
use ehviewer_storage::paging::{self, GalleryList, Load};
use ehviewer_storage::query;

use crate::data::Data;
use crate::error::Error;

/// One page of the history, newest visit first.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryPage {
    /// The galleries of the page.
    pub galleries: Vec<GalleryItemSummary>,
    /// How many galleries the history (or its matches) holds.
    pub total: i32,
    /// The key of the next page; `None` on the last one.
    pub next: Option<i32>,
}

/// The listed form of a stored gallery.
fn listed(gallery: Gallery) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id: gallery.gid,
        title: gallery.title.unwrap_or_default(),
        token: gallery.token,
        title_japanese: gallery.title_jpn,
        thumbnail_key: gallery.thumb_key.unwrap_or_default(),
        category: gallery.category,
        posted: gallery.posted.unwrap_or_default(),
        uploader: gallery.uploader,
        disowned: false,
        rating: gallery.rating,
        rated: false,
        tags: gallery.simple_tags.unwrap_or_default(),
        page_count: gallery.pages,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language: gallery.simple_language,
        favorite_slot: gallery.favorite_slot,
        favorite_name: None,
        favorite_note: None,
    }
}

fn read_error(error: paging::Error) -> Error {
    match error {
        paging::Error::Read(error) => Error::Storage(error),
        paging::Error::NegativeItemsBefore => Error::Storage(query::Error::Unreadable),
    }
}

fn page(page: paging::Page<Gallery>, total: i32) -> HistoryPage {
    HistoryPage {
        galleries: page.data.into_iter().map(listed).collect(),
        total,
        next: page.next_key,
    }
}

impl Data {
    /// The first `size` galleries of the history, or of the galleries whose
    /// title matches `keyword`, with the count later pages need.
    ///
    /// # Errors
    /// The error of the database read, a keyword the full-text index cannot
    /// parse included.
    pub fn history_first(&self, keyword: Option<&str>, size: i32) -> Result<HistoryPage, Error> {
        let title = keyword.map(database_search_query);
        let initial = paging::initial_load(
            &self.database(),
            GalleryList::History,
            title.as_deref(),
            Load::Refresh {
                key: None,
                load_size: size,
            },
        )
        .map_err(read_error)?;
        Ok(page(initial.page, initial.item_count))
    }

    /// The `size` galleries of the history that follow the page whose
    /// `next` is `key`; `total` is the count the first page gave.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn history_after(
        &self,
        keyword: Option<&str>,
        key: i32,
        size: i32,
        total: i32,
    ) -> Result<HistoryPage, Error> {
        let title = keyword.map(database_search_query);
        let next = paging::non_initial_load(
            &self.database(),
            GalleryList::History,
            title.as_deref(),
            Load::Append {
                key,
                load_size: size,
            },
            total,
        )
        .map_err(read_error)?;
        Ok(page(next, total))
    }

    /// Removes the gallery from the history; its gallery row stays while
    /// another table references it.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn delete_history(&self, gallery_id: i64) -> Result<(), Error> {
        library::delete_history(&mut self.database(), gallery_id)?;
        Ok(())
    }

    /// Removes every gallery from the history.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn clear_history(&self) -> Result<(), Error> {
        library::clear_history(&mut self.database())?;
        Ok(())
    }
}
