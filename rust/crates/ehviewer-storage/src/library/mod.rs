//! Gallery library records.
//!
//! Rows map by column name; `SIMPLE_TAGS` splits on `", "` and `RATING` is read
//! as a double and narrowed to `f32`. Queries run only on the current
//! `EhDatabase` version. Paging and full-text search queries are not here (see
//! `paging`); writes are in `writes`. Errors and `Debug` never carry stored
//! values.

use crate::{
    query::{self, Error, Store, redacted_debug},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use rusqlite::{Params, Row, params_from_iter};
use std::collections::{HashMap, HashSet};

const GALLERY_LOAD: &str = "SELECT * FROM GALLERIES WHERE GID = ?";
const GALLERY_LIST: &str = "SELECT * FROM GALLERIES";
const HISTORY_LIST: &str = "SELECT HISTORY.* FROM HISTORY JOIN GALLERIES USING(GID) ORDER BY TIME";
const LOCAL_FAVORITE_COUNT: &str = "SELECT COUNT(*) FROM LOCAL_FAVORITES";
const LOCAL_FAVORITE_LIST: &str =
    "SELECT LOCAL_FAVORITES.* FROM LOCAL_FAVORITES JOIN GALLERIES USING(GID) ORDER BY TIME";
const LOCAL_FAVORITE_RANDOM: &str =
    "SELECT GALLERIES.* FROM LOCAL_FAVORITES JOIN GALLERIES USING(GID) ORDER BY RANDOM() LIMIT 1";
const LOCAL_FAVORITE_CONTAINS: &str = "SELECT EXISTS(SELECT * FROM LOCAL_FAVORITES WHERE GID = ?)";
const PROGRESS_PAGE: &str = "SELECT IFNULL(PAGE, 0) FROM PROGRESS WHERE GID = ?";
const PROGRESS_LIST: &str = "SELECT * FROM PROGRESS";

/// Splits `SIMPLE_TAGS` on `", "`, keeping empty parts.
const SIMPLE_TAGS_SEPARATOR: &str = ", ";

/// One `GALLERIES` row.
#[derive(Clone, PartialEq)]
pub struct Gallery {
    /// `GID`.
    pub gid: i64,
    /// `TOKEN`.
    pub token: String,
    /// `TITLE`.
    pub title: Option<String>,
    /// `TITLE_JPN`.
    pub title_jpn: Option<String>,
    /// `THUMB`.
    pub thumb_key: Option<String>,
    /// `CATEGORY`.
    pub category: i32,
    /// `POSTED`.
    pub posted: Option<String>,
    /// `UPLOADER`.
    pub uploader: Option<String>,
    /// `RATING`, read as a double and narrowed to `f32`.
    pub rating: f32,
    /// `SIMPLE_TAGS`, split on `", "`.
    pub simple_tags: Option<Vec<String>>,
    /// `PAGES`.
    pub pages: i32,
    /// `SIMPLE_LANGUAGE`.
    pub simple_language: Option<String>,
    /// `FAVORITE_SLOT`.
    pub favorite_slot: i32,
}

/// One `HISTORY` or `LOCAL_FAVORITES` row.
#[derive(Clone, Eq, PartialEq)]
pub struct TimeRecord {
    /// `GID`.
    pub gid: i64,
    /// `TIME` in epoch milliseconds.
    pub time: i64,
}

/// One `PROGRESS` row.
#[derive(Clone, Eq, PartialEq)]
pub struct Progress {
    /// `GID`.
    pub gid: i64,
    /// `PAGE`.
    pub page: i32,
}

redacted_debug!(Gallery, TimeRecord, Progress);

mod writes;
pub use writes::{
    clear_history, clear_progress, delete_all_history, delete_gallery, delete_gallery_by_key,
    delete_history, delete_history_by_key, delete_local_favorite_by_key,
    insert_or_ignore_galleries, insert_or_ignore_history, insert_or_ignore_local_favorites,
    insert_or_ignore_progress, put_gallery, put_history, put_local_favorite, put_local_favorites,
    put_read_progress, remove_local_favorite, remove_local_favorites, update_favorite_slot,
    update_galleries, update_gallery, upsert_history, upsert_local_favorite,
};
pub(crate) use writes::{try_delete_galleries, try_delete_gallery};

/// Maps a `GALLERIES` row, shared with the download relation loader.
pub(crate) fn gallery_row(row: &Row<'_>) -> Result<Gallery, Corrupt> {
    Ok(Gallery {
        gid: room_values::long(row, "GID")?,
        token: room_values::text(row, "TOKEN")?,
        title: room_values::nullable_text(row, "TITLE")?,
        title_jpn: room_values::nullable_text(row, "TITLE_JPN")?,
        thumb_key: room_values::nullable_text(row, "THUMB")?,
        category: room_values::int(row, "CATEGORY")?,
        posted: room_values::nullable_text(row, "POSTED")?,
        uploader: room_values::nullable_text(row, "UPLOADER")?,
        rating: room_values::float(row, "RATING")?,
        simple_tags: room_values::nullable_text(row, "SIMPLE_TAGS")?.map(|tags| {
            tags.split(SIMPLE_TAGS_SEPARATOR)
                .map(str::to_owned)
                .collect()
        }),
        pages: room_values::int(row, "PAGES")?,
        simple_language: room_values::nullable_text(row, "SIMPLE_LANGUAGE")?,
        favorite_slot: room_values::int(row, "FAVORITE_SLOT")?,
    })
}

fn time_row(row: &Row<'_>) -> Result<TimeRecord, Corrupt> {
    Ok(TimeRecord {
        gid: room_values::long(row, "GID")?,
        time: room_values::long(row, "TIME")?,
    })
}

fn rows<T>(
    store: &Store,
    sql: &str,
    map: impl Fn(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    query::rows(store, Database::Eh, sql, [], map)
}

fn first<T>(
    store: &Store,
    sql: &str,
    params: impl Params,
    map: impl FnOnce(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Option<T>, Error> {
    query::first(store, Database::Eh, sql, params, map)
}

/// The gallery with `gid`, if stored.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn gallery(store: &Store, gid: i64) -> Result<Option<Gallery>, Error> {
    first(store, GALLERY_LOAD, [gid], gallery_row)
}

/// All galleries; there is no `ORDER BY`, so rows follow `SQLite`'s table scan.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn galleries(store: &Store) -> Result<Vec<Gallery>, Error> {
    rows(store, GALLERY_LIST, gallery_row)
}

/// History rows whose gallery exists, by `TIME`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn history(store: &Store) -> Result<Vec<TimeRecord>, Error> {
    rows(store, HISTORY_LIST, time_row)
}

/// Local favorites whose gallery exists, by `TIME`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn local_favorites(store: &Store) -> Result<Vec<TimeRecord>, Error> {
    rows(store, LOCAL_FAVORITE_LIST, time_row)
}

/// The number of `LOCAL_FAVORITES` rows, joined or not.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn local_favorite_count(store: &Store) -> Result<i32, Error> {
    first(store, LOCAL_FAVORITE_COUNT, [], |row| {
        room_values::int(row, 0)
    })
    .map(Option::unwrap_or_default)
}

/// Whether `gid` is a local favorite.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn is_local_favorite(store: &Store, gid: i64) -> Result<bool, Error> {
    first(store, LOCAL_FAVORITE_CONTAINS, [gid], |row| {
        room_values::int(row, 0).map(|exists| exists != 0)
    })
    .map(Option::unwrap_or_default)
}

/// Which of `gids` are local favorites.
///
/// # Errors
///
/// A redacted [`Error`]; no partial set is returned.
pub fn local_favorite_ids(store: &Store, gids: &[i64]) -> Result<HashSet<i64>, Error> {
    if gids.is_empty() {
        return Ok(HashSet::new());
    }
    let connection = query::current(store, Database::Eh)?;
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| Error::Unreadable)?;
    let mut found = HashSet::new();
    for batch in gids.chunks(999) {
        let sql = query::in_clause_sql(
            "SELECT GID FROM LOCAL_FAVORITES WHERE GID IN (",
            batch.len(),
        );
        for gid in query::collect(&transaction, &sql, params_from_iter(batch), |row| {
            room_values::long(row, 0)
        })? {
            found.insert(gid);
        }
    }
    Ok(found)
}

/// One favorited gallery chosen by `RANDOM()`.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn random_local_favorite(store: &Store) -> Result<Option<Gallery>, Error> {
    first(store, LOCAL_FAVORITE_RANDOM, [], gallery_row)
}

/// The saved page of `gid`; `0` when no row exists.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn progress_page(store: &Store, gid: i64) -> Result<i32, Error> {
    first(store, PROGRESS_PAGE, [gid], |row| room_values::int(row, 0))
        .map(Option::unwrap_or_default)
}

/// The saved pages of `gids`; galleries without a row are omitted.
///
/// # Errors
///
/// A redacted [`Error`]; no partial map is returned.
pub fn read_pages(store: &Store, gids: &[i64]) -> Result<HashMap<i64, i32>, Error> {
    if gids.is_empty() {
        return Ok(HashMap::new());
    }
    let connection = query::current(store, Database::Eh)?;
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| Error::Unreadable)?;
    let mut pages = HashMap::new();
    for batch in gids.chunks(999) {
        let sql = query::in_clause_sql(
            "SELECT GID, IFNULL(PAGE, 0) FROM PROGRESS WHERE GID IN (",
            batch.len(),
        );
        for (gid, page) in query::collect(&transaction, &sql, params_from_iter(batch), |row| {
            Ok((room_values::long(row, 0)?, room_values::int(row, 1)?))
        })? {
            pages.insert(gid, page);
        }
    }
    Ok(pages)
}

/// All `PROGRESS` rows; there is no `ORDER BY`, so rows follow `SQLite`'s table scan.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn progress(store: &Store) -> Result<Vec<Progress>, Error> {
    rows(store, PROGRESS_LIST, |row| {
        Ok(Progress {
            gid: room_values::long(row, "GID")?,
            page: room_values::int(row, "PAGE")?,
        })
    })
}
