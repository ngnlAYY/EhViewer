//! Read-only search suggestions through the original Room `SearchDao` queries.
//!
//! SQL is verbatim from the Room-generated `SearchDao` (room-compiler 2.8.4 KSP)
//! and runs only on the current `SearchDatabase` version. `rawSuggestions` uses
//! `LIKE`, which every storage connection evaluates like Android's ICU-enabled
//! platform `SQLite` (Unicode simple case folding); `%` and `_` in the prefix
//! stay wildcards, as in the original. Errors and `Debug` never carry stored
//! values.

use crate::{
    inspection::ReadOnlyCopy,
    query::{self, Error, redacted_debug},
    room_values,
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

fn suggestions(
    copy: &ReadOnlyCopy,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<Suggestion>, Error> {
    query::rows(copy, Database::Search, sql, params, |row| {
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
pub fn matching(copy: &ReadOnlyCopy, prefix: &str, limit: i32) -> Result<Vec<Suggestion>, Error> {
    suggestions(copy, MATCHING, (prefix, i64::from(limit)))
}

/// `SearchDao.list(limit)`; a negative limit is unbounded.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn recent(copy: &ReadOnlyCopy, limit: i32) -> Result<Vec<Suggestion>, Error> {
    suggestions(copy, RECENT, [i64::from(limit)])
}
