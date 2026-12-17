//! The database files the services open.

use std::sync::Arc;

use ehviewer_data::clock::Clock;
use ehviewer_data::search_history::SearchHistory;
use ehviewer_database::schema::Database;
use ehviewer_storage::writer::{self, Writer};

use crate::services::{Environment, Error, Layout};

/// The recorded searches in the `SearchDatabase` file under `layout`. A
/// database that cannot be opened is logged and leaves the search bar without
/// history.
pub(in crate::services) fn open_search_history(
    layout: &Layout,
    environment: &Environment,
    clock: &Arc<dyn Clock>,
) -> Option<Arc<SearchHistory>> {
    match writer::open_or_create(
        &layout.search_database,
        Database::Search,
        &environment.database,
    ) {
        Ok(database) => Some(Arc::new(SearchHistory::new(database, Arc::clone(clock)))),
        Err(error) => {
            log::error!("search history: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests;

/// A writer of the `EhDatabase` file under `layout`.
pub(in crate::services) fn open_database(
    layout: &Layout,
    environment: &Environment,
) -> Result<Writer, Error> {
    Ok(writer::open(
        &layout.database,
        Database::Eh,
        &environment.database,
    )?)
}
