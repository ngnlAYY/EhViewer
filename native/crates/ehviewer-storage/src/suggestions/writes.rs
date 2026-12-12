//! `SearchDao` writes on the current `SearchDatabase`.
//!
//! Statements and bindings are verbatim from the generated `SearchDao_Impl`
//! (room-compiler 2.8.4 KSP), one `BEGIN IMMEDIATE` transaction per DAO call
//! through `writer`. `SearchDatabase` has no foreign keys and its `onOpen`
//! leaves them off.

use crate::{
    query::{Error, redacted_debug},
    room_writes,
    writer::Writer,
};
use ehviewer_database::schema::Database;

const SEARCH_INSERT: &str =
    "INSERT OR ABORT INTO `suggestions` (`date`,`query`,`_id`) VALUES (?,?,?)";
const SEARCH_CLEAR: &str = "DELETE FROM suggestions";
const SEARCH_DELETE_QUERY: &str = "DELETE FROM suggestions WHERE `query` = ?";

/// One `suggestions` row (`com.ehviewer.core.database.model.Search`).
#[derive(Clone, Eq, PartialEq)]
pub struct Search {
    /// `date` in epoch milliseconds.
    pub date: i64,
    /// `query`.
    pub query: String,
    /// `_id`; `None` lets `SQLite` choose it.
    pub id: Option<i32>,
}

redacted_debug!(Search);

/// `SearchDao.insert(search)`: `INSERT OR ABORT`.
///
/// # Errors
///
/// [`Error::Constraint`] for an existing `_id`; nothing is written on error.
pub fn insert_search(writer: &mut Writer, search: &Search) -> Result<(), Error> {
    writer.write(Database::Search, |connection| {
        room_writes::one(
            connection,
            SEARCH_INSERT,
            (search.date, &search.query, search.id.map(i64::from)),
        )
    })
}

/// `SearchDao.clear()` (the privacy setting's "clear search history").
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn clear_searches(writer: &mut Writer) -> Result<(), Error> {
    writer.write(Database::Search, |connection| {
        room_writes::one(connection, SEARCH_CLEAR, [])
    })
}

/// `SearchDao.deleteQuery(query)`: every row with exactly this text.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_query(writer: &mut Writer, query: &str) -> Result<(), Error> {
    writer.write(Database::Search, |connection| {
        room_writes::one(connection, SEARCH_DELETE_QUERY, [query])
    })
}

/// The storage half of `SearchBarScreen.onApplySearch`: for a non-empty resolved
/// query, `deleteQuery` then `insert(Search(date, query))`, two transactions.
///
/// # Errors
///
/// A redacted [`Error`]; a failed insert keeps the delete.
pub fn record_search(writer: &mut Writer, query: &str, date: i64) -> Result<(), Error> {
    if query.is_empty() {
        return Ok(());
    }
    delete_query(writer, query)?;
    insert_search(
        writer,
        &Search {
            date,
            query: query.to_owned(),
            id: None,
        },
    )
}
