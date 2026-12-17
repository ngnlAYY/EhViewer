//! The saved quick searches.

use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_domain::quick_search::{self, Check, Created, NameError, Saved};
use ehviewer_storage::lists::{self, QuickSearch};

use crate::data::Data;
use crate::error::Error;

/// The result of [`Data::add_quick_search`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Added {
    /// The quick search as stored, with its id and position.
    Stored(QuickSearch),
    /// The name was refused; nothing is stored.
    Refused(NameError),
}

/// The query fields of a saved quick search.
fn snapshot(search: &QuickSearch) -> QuickSearchSnapshot {
    QuickSearchSnapshot {
        mode: search.mode,
        category: search.category,
        keyword: search.keyword.clone(),
        advanced_search: search.advance_search,
        minimum_rating: search.min_rating,
        page_from: search.page_from,
        page_to: search.page_to,
    }
}

impl Data {
    /// The saved quick searches in their order.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn quick_searches(&self) -> Result<Vec<QuickSearch>, Error> {
        Ok(lists::quick_searches(&self.database())?)
    }

    /// Checks whether `current` may be saved as a quick search and finds the
    /// first saved one with the same query that resumes after the same
    /// gallery: `first_gallery_id` is the first gallery the list shows.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] for a query that cannot be saved, and the error
    /// of the database read.
    pub fn check_quick_search(
        &self,
        current: &QuickSearchSnapshot,
        first_gallery_id: i64,
    ) -> Result<Check, Error> {
        let saved: Vec<Saved> = self
            .quick_searches()?
            .iter()
            .map(|search| Saved {
                query: snapshot(search),
                name: search.name.clone(),
            })
            .collect();
        quick_search::check(current, &saved, first_gallery_id).map_err(|_| Error::InvalidInput)
    }

    /// Saves `query` as a quick search named `input` (trimmed, with `@next`
    /// appended when `save_progress` is set), after the saved ones.
    ///
    /// # Errors
    /// The error of the database read and write.
    pub fn add_quick_search(
        &self,
        query: &QuickSearchSnapshot,
        input: &str,
        save_progress: bool,
        next: i64,
    ) -> Result<Added, Error> {
        let names: Vec<String> = self
            .quick_searches()?
            .into_iter()
            .map(|search| search.name)
            .collect();
        match quick_search::create(input, save_progress, next, &names) {
            Created::Rejected(error) => Ok(Added::Refused(error)),
            Created::Name { name, position } => {
                let mut search = QuickSearch {
                    id: None,
                    name,
                    mode: query.mode,
                    category: query.category,
                    keyword: query.keyword.clone(),
                    advance_search: query.advanced_search,
                    min_rating: query.minimum_rating,
                    page_from: query.page_from,
                    page_to: query.page_to,
                    position: i32::try_from(position).unwrap_or(i32::MAX),
                };
                search.id = Some(lists::insert_quick_search(&mut self.database(), &search)?);
                Ok(Added::Stored(search))
            }
        }
    }

    /// Deletes a quick search and closes the gap in the positions after it.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn remove_quick_search(&self, search: &QuickSearch) -> Result<(), Error> {
        Ok(lists::remove_quick_search(&mut self.database(), search)?)
    }

    /// Stores the order and fields of quick searches, as they are given.
    ///
    /// # Errors
    /// The error of the database write; the write is all or nothing.
    pub fn save_quick_search_order(&self, searches: &[QuickSearch]) -> Result<(), Error> {
        Ok(lists::update_quick_searches(
            &mut self.database(),
            searches,
        )?)
    }
}
