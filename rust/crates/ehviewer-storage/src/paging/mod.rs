//! Limit/offset paging sources for the lazy gallery lists.
//!
//! The history and local favorites lists, with and without a `GALLERIES_FTS MATCH`
//! title, page over verbatim SQL with room-paging's limit/offset arithmetic
//! (`getLimit`, `getOffset`, the item count and the clipped refresh key): the
//! first load counts and reads in one deferred read transaction, and later loads
//! reuse the count the caller kept. `i32` arithmetic wraps and `SQLite` applies
//! `LIMIT`/`OFFSET` (a negative limit is unbounded, a negative offset is zero).
//! the `parity/room-paging` lane checks every case against the pinned jars.
//!
//! Invalidating a source after a write belongs to change notifications
//! (`invalidation`): a caller that writes must start a new initial load. Errors and
//! `Debug` never carry stored values or the search text.

use crate::{
    library::{self, Gallery},
    query::{self, Store},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use rusqlite::{Connection, Params, Row, ToSql, params_from_iter};
use std::fmt;

const HISTORY: &str =
    "SELECT GALLERIES.* FROM HISTORY JOIN GALLERIES USING(GID) ORDER BY TIME DESC";
/// The title query keeps the newline and indent of its multi-line source.
const HISTORY_TITLE: &str = "SELECT GALLERIES.* FROM HISTORY JOIN GALLERIES USING(GID)
        JOIN GALLERIES_FTS ON GALLERIES.rowid = docid WHERE GALLERIES_FTS MATCH ? ORDER BY TIME DESC";
const LOCAL_FAVORITES: &str =
    "SELECT GALLERIES.* FROM LOCAL_FAVORITES JOIN GALLERIES USING(GID) ORDER BY TIME DESC";
const LOCAL_FAVORITES_TITLE: &str = "SELECT GALLERIES.* FROM LOCAL_FAVORITES JOIN GALLERIES USING(GID)
        JOIN GALLERIES_FTS ON GALLERIES.rowid = docid WHERE GALLERIES_FTS MATCH ? ORDER BY TIME DESC";

/// A lazy gallery list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GalleryList {
    /// Viewed galleries, newest first.
    History,
    /// Local favorites, newest first.
    LocalFavorites,
}

impl GalleryList {
    /// The verbatim source query; `title` selects the full-text variant.
    fn source(self, title: bool) -> &'static str {
        match (self, title) {
            (Self::History, false) => HISTORY,
            (Self::History, true) => HISTORY_TITLE,
            (Self::LocalFavorites, false) => LOCAL_FAVORITES,
            (Self::LocalFavorites, true) => LOCAL_FAVORITES_TITLE,
        }
    }
}

/// The parameters of one load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Load {
    /// The initial load; a missing key reads as 0.
    Refresh {
        /// `key`.
        key: Option<i32>,
        /// `loadSize`.
        load_size: i32,
    },
    /// A load before the key.
    Prepend {
        /// `key`.
        key: i32,
        /// `loadSize`.
        load_size: i32,
    },
    /// A load after the key.
    Append {
        /// `key`.
        key: i32,
        /// `loadSize`.
        load_size: i32,
    },
}

/// One loaded page.
#[derive(Clone, PartialEq)]
pub struct Page<T> {
    /// The rows, in query order.
    pub data: Vec<T>,
    /// The key of the previous page, if any.
    pub prev_key: Option<i32>,
    /// The key of the next page, if any.
    pub next_key: Option<i32>,
    /// The offset; `i32::MIN` means undefined.
    pub items_before: i32,
    /// `itemsAfter`.
    pub items_after: i32,
}

impl<T> fmt::Debug for Page<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page")
            .field("len", &self.data.len())
            .field("prev_key", &self.prev_key)
            .field("next_key", &self.next_key)
            .field("items_before", &self.items_before)
            .field("items_after", &self.items_after)
            .finish()
    }
}

/// The first load of a paging source: its page and the count later loads reuse.
#[derive(Clone, Debug, PartialEq)]
pub struct InitialPage<T> {
    /// `SELECT COUNT(*)` of the source, read with `getInt`.
    pub item_count: i32,
    /// The page.
    pub page: Page<T>,
}

/// Redacted paging failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The store, the query or a row failed like any read.
    Read(query::Error),
    /// A negative `itemsBefore` is rejected; only negative keys reach it.
    NegativeItemsBefore,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => error.fmt(f),
            Self::NegativeItemsBefore => f.write_str("page would start before the first item"),
        }
    }
}

impl std::error::Error for Error {}

impl From<query::Error> for Error {
    fn from(error: query::Error) -> Self {
        Self::Read(error)
    }
}

/// The limit and offset for `key` (`0` when absent).
fn window(load: Load, item_count: i32) -> (i32, i32) {
    match load {
        Load::Prepend { key, load_size } => (
            key.min(load_size),
            if key < load_size {
                0
            } else {
                key.wrapping_sub(load_size)
            },
        ),
        Load::Append { key, load_size } => (load_size, key),
        Load::Refresh { key, load_size } => {
            let key = key.unwrap_or(0);
            let last = item_count.wrapping_sub(load_size);
            (load_size, if key >= last { last.max(0) } else { key })
        }
    }
}

/// The row count of the source: the first column of the first row, else 0.
fn count(connection: &Connection, source: &str, params: impl Params) -> Result<i32, Error> {
    let sql = format!("SELECT COUNT(*) FROM ( {source} )");
    let count = query::single(connection, &sql, params, |row| room_values::int(row, 0))?;
    Ok(count.unwrap_or_default())
}

/// Reads one page, mapping each row through `map`.
fn page<T>(
    connection: &Connection,
    source: &str,
    params: &[&dyn ToSql],
    load: Load,
    item_count: i32,
    map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Page<T>, Error> {
    let (limit, offset) = window(load, item_count);
    let sql = format!("SELECT * FROM ( {source} ) LIMIT ? OFFSET ?");
    let mut bound = Vec::with_capacity(params.len() + 2);
    bound.extend_from_slice(params);
    bound.push(&limit);
    bound.push(&offset);
    let data = query::collect(connection, &sql, params_from_iter(bound), map)?;
    // A list never holds more than `i32::MAX` rows.
    let size = i32::try_from(data.len()).unwrap_or(i32::MAX);
    let next_position = offset.wrapping_add(size);
    if offset < 0 && offset != i32::MIN {
        return Err(Error::NegativeItemsBefore);
    }
    Ok(Page {
        prev_key: (offset > 0 && !data.is_empty()).then_some(offset),
        next_key: (!data.is_empty() && size >= limit && next_position < item_count)
            .then_some(next_position),
        items_before: offset,
        items_after: item_count.wrapping_sub(next_position).max(0),
        data,
    })
}

/// The total item count of `list` without loading any rows.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn item_count(store: &Store, list: GalleryList, title: Option<&str>) -> Result<i32, Error> {
    let connection = query::current(store, Database::Eh)?;
    let source = list.source(title.is_some());
    count(connection, source, params_from_iter(title))
}

/// The first load of `list`: count and page
/// in one deferred read transaction.
///
/// `title` is the whole `GALLERIES_FTS MATCH` argument the caller built, parsed
/// with `SQLite`'s standard query syntax like Android's platform `SQLite`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial page is returned.
pub fn initial_load(
    store: &Store,
    list: GalleryList,
    title: Option<&str>,
    load: Load,
) -> Result<InitialPage<Gallery>, Error> {
    let connection = query::current(store, Database::Eh)?;
    let source = list.source(title.is_some());
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| query::Error::Unreadable)?;
    // The title variant binds its MATCH argument; the plain one binds nothing.
    let item_count = count(&transaction, source, params_from_iter(title))?;
    let title_param = title.as_ref().map(|t| t as &dyn ToSql);
    let page = page(
        &transaction,
        source,
        title_param.as_slice(),
        load,
        item_count,
        library::gallery_row,
    )?;
    Ok(InitialPage { item_count, page })
}

/// A later load of `list` with the
/// `item_count` of its initial load.
///
/// # Errors
///
/// A redacted [`Error`]; no partial page is returned.
pub fn non_initial_load(
    store: &Store,
    list: GalleryList,
    title: Option<&str>,
    load: Load,
    item_count: i32,
) -> Result<Page<Gallery>, Error> {
    let connection = query::current(store, Database::Eh)?;
    let source = list.source(title.is_some());
    let title_param = title.as_ref().map(|t| t as &dyn ToSql);
    page(
        connection,
        source,
        title_param.as_slice(),
        load,
        item_count,
        library::gallery_row,
    )
}

/// The refresh key: start
/// half an initial load before the anchor, never before 0.
#[must_use]
pub fn refresh_key(anchor_position: Option<i32>, initial_load_size: i32) -> Option<i32> {
    anchor_position.map(|anchor| anchor.wrapping_sub(initial_load_size / 2).max(0))
}

#[cfg(test)]
mod tests;
