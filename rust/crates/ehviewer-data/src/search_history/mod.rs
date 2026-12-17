//! The recorded searches the search bar suggests from.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ehviewer_storage::suggestions;
use ehviewer_storage::writer::Writer;

use crate::clock::Clock;
use crate::error::Error;

/// The recorded searches in the `SearchDatabase`, newest first.
pub struct SearchHistory {
    database: Mutex<Writer>,
    clock: Arc<dyn Clock>,
}

impl SearchHistory {
    /// The history in `database`, a writer of the current `SearchDatabase`;
    /// `clock` dates the searches it records.
    #[must_use]
    pub fn new(database: Writer, clock: Arc<dyn Clock>) -> Self {
        Self {
            database: Mutex::new(database),
            clock,
        }
    }

    fn database(&self) -> MutexGuard<'_, Writer> {
        self.database.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Up to `limit` distinct recorded searches that start with `prefix`,
    /// newest first; the most recent ones while `prefix` is blank.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn suggestions(&self, prefix: &str, limit: u32) -> Result<Vec<String>, Error> {
        let limit = i32::try_from(limit).unwrap_or(i32::MAX);
        Ok(suggestions::suggestions(&self.database(), prefix, limit)?
            .into_iter()
            .map(|suggestion| suggestion.query)
            .collect())
    }

    /// Records `query` as the newest search; an empty one is not recorded.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn record(&self, query: &str) -> Result<(), Error> {
        Ok(suggestions::record_search(
            &mut self.database(),
            query,
            self.clock.now_millis(),
        )?)
    }

    /// Deletes every record of `query`.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn delete(&self, query: &str) -> Result<(), Error> {
        Ok(suggestions::delete_query(&mut self.database(), query)?)
    }

    /// Deletes every recorded search.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn clear(&self) -> Result<(), Error> {
        Ok(suggestions::clear_searches(&mut self.database())?)
    }
}

#[cfg(test)]
mod tests;
