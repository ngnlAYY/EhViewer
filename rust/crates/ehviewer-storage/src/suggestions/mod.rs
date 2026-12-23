//! Search suggestions and search history on the current `SearchDatabase` version.

use crate::{
    query::{self, Error, Store, redacted_debug},
    room_values,
};
use ehviewer_database::schema::Database;
use ehviewer_domain::text_spans::is_text_whitespace;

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

/// Distinct queries starting with `prefix`, the most recent first; a negative
/// limit is unbounded. The match is `LIKE` as Android's ICU-enabled platform
/// `SQLite` evaluates it, so `%` and `_` in `prefix` stay wildcards.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn matching(store: &Store, prefix: &str, limit: i32) -> Result<Vec<Suggestion>, Error> {
    rows(store, MATCHING, (prefix, i64::from(limit)))
}

/// The most recent distinct queries; a negative limit is unbounded.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn recent(store: &Store, limit: i32) -> Result<Vec<Suggestion>, Error> {
    rows(store, RECENT, [i64::from(limit)])
}

/// [`recent`] when `prefix` is blank (all whitespace), else [`matching`].
///
/// # Errors
///
/// As the query it runs.
pub fn suggestions(store: &Store, prefix: &str, limit: i32) -> Result<Vec<Suggestion>, Error> {
    if prefix.chars().all(is_text_whitespace) {
        recent(store, limit)
    } else {
        matching(store, prefix, limit)
    }
}
