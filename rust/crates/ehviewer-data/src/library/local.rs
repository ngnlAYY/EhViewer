//! The local favorites as a list reads them: newest first, a page at a time,
//! optionally narrowed by a search text.

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::library::database_search_query;
use ehviewer_storage::library;
use ehviewer_storage::paging::{self, GalleryList, Load};

use crate::data::Data;
use crate::error::Error;

/// One page of the local favorites.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalFavoritesPage {
    /// The galleries of the page, newest favorite first.
    pub galleries: Vec<GalleryItemSummary>,
    /// The offset of the page after this one, when there is one.
    pub next: Option<usize>,
}

impl Data {
    /// The local favorites from `offset` on, at most `size` of them, newest
    /// first. With a `keyword` only the galleries whose title the full-text
    /// index matches (the keyword as a prefix and suffix wildcard query) are
    /// listed.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] for an offset or size beyond what the database
    /// counts in, and the error of the database read, which includes a keyword
    /// the full-text index cannot parse.
    pub fn local_favorites(
        &self,
        keyword: Option<&str>,
        offset: usize,
        size: usize,
    ) -> Result<LocalFavoritesPage, Error> {
        let title = keyword.map(database_search_query);
        let title = title.as_deref();
        let load_size = i32::try_from(size).map_err(|_| Error::InvalidInput)?;
        let key = i32::try_from(offset).map_err(|_| Error::InvalidInput)?;
        let database = self.database();
        let first = Load::Refresh {
            key: None,
            load_size,
        };
        let page = if offset == 0 {
            paging::initial_load(&database, GalleryList::LocalFavorites, title, first)
                .map(|initial| initial.page)
        } else {
            paging::item_count(&database, GalleryList::LocalFavorites, title).and_then(|count| {
                let load = Load::Append { key, load_size };
                paging::non_initial_load(&database, GalleryList::LocalFavorites, title, load, count)
            })
        }
        .map_err(|error| match error {
            paging::Error::Read(error) => Error::Storage(error),
            paging::Error::NegativeItemsBefore => Error::InvalidInput,
        })?;
        Ok(LocalFavoritesPage {
            galleries: page.data.into_iter().map(Into::into).collect(),
            next: page.next_key.and_then(|next| usize::try_from(next).ok()),
        })
    }

    /// The number of local favorites.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn local_favorite_count(&self) -> Result<usize, Error> {
        let count = library::local_favorite_count(&self.database())?;
        Ok(usize::try_from(count).unwrap_or_default())
    }

    /// One local favorite chosen at random, when there is one.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn random_local_favorite(&self) -> Result<Option<GalleryItemSummary>, Error> {
        let gallery = library::random_local_favorite(&self.database())?;
        Ok(gallery.map(Into::into))
    }
}
