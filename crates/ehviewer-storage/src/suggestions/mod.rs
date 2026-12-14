//! Search suggestions through the original Room `SearchDao` queries.
//!
//! SQL is verbatim from the Room-generated `SearchDao` (room-compiler 2.8.4 KSP)
//! and runs only on the current `SearchDatabase` version. `rawSuggestions` uses
//! `LIKE`, which every storage connection evaluates like Android's ICU-enabled
//! platform `SQLite` (Unicode simple case folding); `%` and `_` in the prefix
//! stay wildcards, as in the original. Writes are in `writes`. Errors and
//! `Debug` never carry stored values.

use crate::{
    query::{self, Error, Store, redacted_debug},
    room_values,
    validation::kotlin_whitespace,
};
use ehviewer_database::schema::Database;

const MATCHING: &str = "SELECT DISTINCT `query` FROM suggestions WHERE `query` LIKE ? || '%' ORDER BY date DESC LIMIT ?";
const RECENT: &str = "SELECT DISTINCT `query` FROM suggestions ORDER BY date DESC LIMIT ?";

/// One distinct suggestion text.
#[derive(Clone, Eq, PartialEq)]
pub struct Suggestion {
    /// `query`.
    pub query: String,
}

redacted_debug!(Suggestion);

mod writes;
pub use writes::{Search, clear_searches, delete_query, insert_search, record_search};

fn rows(store: &Store, sql: &str, params: impl rusqlite::Params) -> Result<Vec<Suggestion>, Error> {
    query::rows(store, Database::Search, sql, params, |row| {
        Ok(Suggestion {
            query: room_values::text(row, 0)?,
        })
    })
}

/// `SearchDao.rawSuggestions(prefix, limit)`; a negative limit is unbounded.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn matching(store: &Store, prefix: &str, limit: i32) -> Result<Vec<Suggestion>, Error> {
    rows(store, MATCHING, (prefix, i64::from(limit)))
}

/// `SearchDao.list(limit)`; a negative limit is unbounded.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn recent(store: &Store, limit: i32) -> Result<Vec<Suggestion>, Error> {
    rows(store, RECENT, [i64::from(limit)])
}

/// `SearchDao.suggestions(prefix, limit)`, the search bar's extension:
/// [`recent`] when `prefix` is blank (Kotlin `isBlank`), else [`matching`].
///
/// # Errors
///
/// As the query it runs.
pub fn suggestions(store: &Store, prefix: &str, limit: i32) -> Result<Vec<Suggestion>, Error> {
    if prefix.chars().all(kotlin_whitespace) {
        recent(store, limit)
    } else {
        matching(store, prefix, limit)
    }
}
