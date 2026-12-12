//! Room's `LimitOffsetPagingSource` for the lazy gallery lists.
//!
//! `HistoryDao.joinListLazy()`, `joinListLazy(title)` and the `LocalFavoritesDao`
//! pair return room-paging 2.8.4 `LimitOffsetPagingSource`s over verbatim SQL.
//! This ports `RoomPagingUtil` (`getLimit`, `getOffset`, `queryDatabase`,
//! `queryItemCount`, `getClippedRefreshKey`) and the `CommonLimitOffsetImpl`
//! split: the first load counts and reads in one deferred read transaction, and
//! later loads reuse the count the caller kept. `Int` arithmetic wraps like the
//! JVM and `SQLite` applies `LIMIT`/`OFFSET` (a negative limit is unbounded, a
//! negative offset is zero). The room-paging lane proves every case against the
//! pinned jars.
//!
//! Room also answers `LoadResult.Invalid` once its `InvalidationTracker` saw a
//! write to the source tables. Copies are read-only, so that belongs to change
//! notifications: a caller that writes must start a new initial load. Errors and
//! `Debug` never carry stored values or the search text.

use crate::{
    inspection::ReadOnlyCopy,
    library::{self, Gallery},
    query,
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use rusqlite::{Connection, Params, Row, params_from_iter};
use std::fmt;

const HISTORY: &str =
    "SELECT GALLERIES.* FROM HISTORY JOIN GALLERIES USING(GID) ORDER BY TIME DESC";
/// `trimMargin()` of the DAO's multi-line `@Query`, newline and indent included.
const HISTORY_TITLE: &str = "SELECT GALLERIES.* FROM HISTORY JOIN GALLERIES USING(GID)
        JOIN GALLERIES_FTS ON GALLERIES.rowid = docid WHERE GALLERIES_FTS MATCH ? ORDER BY TIME DESC";
const LOCAL_FAVORITES: &str =
    "SELECT GALLERIES.* FROM LOCAL_FAVORITES JOIN GALLERIES USING(GID) ORDER BY TIME DESC";
const LOCAL_FAVORITES_TITLE: &str = "SELECT GALLERIES.* FROM LOCAL_FAVORITES JOIN GALLERIES USING(GID)
        JOIN GALLERIES_FTS ON GALLERIES.rowid = docid WHERE GALLERIES_FTS MATCH ? ORDER BY TIME DESC";

/// A lazy gallery list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GalleryList {
    /// `HistoryDao.joinListLazy`: viewed galleries, newest first.
    History,
    /// `LocalFavoritesDao.joinListLazy`: local favorites, newest first.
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

/// `PagingSource.LoadParams<Int>`; the placeholder flag never reaches Room.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Load {
    /// `LoadParams.Refresh`; Room reads a missing key as 0.
    Refresh {
        /// `key`.
        key: Option<i32>,
        /// `loadSize`.
        load_size: i32,
    },
    /// `LoadParams.Prepend`.
    Prepend {
        /// `key`.
        key: i32,
        /// `loadSize`.
        load_size: i32,
    },
    /// `LoadParams.Append`.
    Append {
        /// `key`.
        key: i32,
        /// `loadSize`.
        load_size: i32,
    },
}

/// `PagingSource.LoadResult.Page<Int, T>`.
#[derive(Clone, PartialEq)]
pub struct Page<T> {
    /// `data`, in query order.
    pub data: Vec<T>,
    /// `prevKey`.
    pub prev_key: Option<i32>,
    /// `nextKey`.
    pub next_key: Option<i32>,
    /// `itemsBefore`: the offset; `i32::MIN` is Paging's `COUNT_UNDEFINED`.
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
    /// The copy, the query or a row failed like any DAO read.
    Read(query::Error),
    /// `LoadResult.Page` rejects a negative `itemsBefore` and Room's `load` turns
    /// that into `LoadResult.Error`; only negative keys reach it.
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

/// `getLimit` and `getOffset` for `key = params.key ?: 0`.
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

/// `queryItemCount`: `if (step()) getInt(0) else 0`.
fn count(connection: &Connection, source: &str, params: impl Params) -> Result<i32, Error> {
    let sql = format!("SELECT COUNT(*) FROM ( {source} )");
    let count = query::single(connection, &sql, params, |row| room_values::int(row, 0))?;
    Ok(count.unwrap_or_default())
}

/// `queryDatabase` with the generated `convertRows` reading each row through `map`.
fn page<T>(
    connection: &Connection,
    source: &str,
    params: impl Params,
    load: Load,
    item_count: i32,
    map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Page<T>, Error> {
    let (limit, offset) = window(load, item_count);
    let sql = format!("SELECT * FROM ( {source} ) LIMIT {limit} OFFSET {offset}");
    let data = query::collect(connection, &sql, params, map)?;
    // A JVM list never holds more than `Int.MAX_VALUE` rows.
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

/// The first load of `list` (`CommonLimitOffsetImpl.initialLoad`): count and page
/// in one deferred read transaction.
///
/// `title` is the whole `GALLERIES_FTS MATCH` argument the caller built, parsed
/// with `SQLite`'s standard query syntax like Android's platform `SQLite`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial page is returned.
pub fn initial_load(
    copy: &ReadOnlyCopy,
    list: GalleryList,
    title: Option<&str>,
    load: Load,
) -> Result<InitialPage<Gallery>, Error> {
    let connection = query::current(copy, Database::Eh)?;
    let source = list.source(title.is_some());
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| query::Error::Unreadable)?;
    // The title variant binds its MATCH argument; the plain one binds nothing.
    let item_count = count(&transaction, source, params_from_iter(title))?;
    let page = page(
        &transaction,
        source,
        params_from_iter(title),
        load,
        item_count,
        library::gallery_row,
    )?;
    Ok(InitialPage { item_count, page })
}

/// A later load of `list` (`CommonLimitOffsetImpl.nonInitialLoad`) with the
/// `item_count` of its initial load.
///
/// # Errors
///
/// A redacted [`Error`]; no partial page is returned.
pub fn non_initial_load(
    copy: &ReadOnlyCopy,
    list: GalleryList,
    title: Option<&str>,
    load: Load,
    item_count: i32,
) -> Result<Page<Gallery>, Error> {
    let connection = query::current(copy, Database::Eh)?;
    let source = list.source(title.is_some());
    page(
        connection,
        source,
        params_from_iter(title),
        load,
        item_count,
        library::gallery_row,
    )
}

/// `LimitOffsetPagingSource.getRefreshKey` (`getClippedRefreshKey`): start
/// half an initial load before the anchor, never before 0.
#[must_use]
pub fn refresh_key(anchor_position: Option<i32>, initial_load_size: i32) -> Option<i32> {
    anchor_position.map(|anchor| anchor.wrapping_sub(initial_load_size / 2).max(0))
}

#[cfg(test)]
mod tests;
