//! Gallery library records. Rows map by column name. Paging and full-text search
//! queries are in [`crate::paging`].

use crate::{
    query::{self, Error, Store, redacted_debug},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use rusqlite::{Params, Row, Statement};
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
const HISTORY_KEYS: &str = "SELECT GALLERIES.GID, GALLERIES.TOKEN FROM HISTORY JOIN GALLERIES \
     USING(GID) ORDER BY TIME DESC";
const LOCAL_FAVORITE_KEYS: &str = "SELECT GALLERIES.GID, GALLERIES.TOKEN FROM LOCAL_FAVORITES \
     JOIN GALLERIES USING(GID) ORDER BY TIME DESC";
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
pub(crate) use writes::try_delete_galleries;
pub use writes::{
    clear_history, clear_progress, delete_all_history, delete_history, delete_history_by_key,
    insert_or_ignore_galleries, insert_or_ignore_history, insert_or_ignore_local_favorites,
    insert_or_ignore_progress, put_gallery, put_gallery_keeping_favorite, put_history,
    put_local_favorite, put_local_favorites, put_read_progress, remove_local_favorites,
    update_favorite_slot, update_galleries, update_galleries_keeping_favorite, update_gallery,
    upsert_history, upsert_local_favorite,
};

/// The listed form of a stored gallery. What the row does not hold is absent:
/// no disowned or rated mark, thumbnail size, favorite name or note.
impl From<Gallery> for GalleryItemSummary {
    fn from(gallery: Gallery) -> Self {
        Self {
            gallery_id: gallery.gid,
            title: gallery.title.unwrap_or_default(),
            token: gallery.token,
            title_japanese: gallery.title_jpn,
            thumbnail_key: gallery.thumb_key.unwrap_or_default(),
            category: gallery.category,
            posted: gallery.posted.unwrap_or_default(),
            uploader: gallery.uploader,
            disowned: false,
            rating: gallery.rating,
            rated: false,
            tags: gallery.simple_tags.unwrap_or_default(),
            page_count: gallery.pages,
            thumbnail_width: 0,
            thumbnail_height: 0,
            language: gallery.simple_language,
            favorite_slot: gallery.favorite_slot,
            favorite_name: None,
            favorite_note: None,
        }
    }
}

impl From<&GalleryItemSummary> for Gallery {
    fn from(gallery: &GalleryItemSummary) -> Self {
        Self {
            gid: gallery.gallery_id,
            token: gallery.token.clone(),
            title: Some(gallery.title.clone()),
            title_jpn: gallery.title_japanese.clone(),
            thumb_key: Some(gallery.thumbnail_key.clone()),
            category: gallery.category,
            posted: Some(gallery.posted.clone()),
            uploader: gallery.uploader.clone(),
            rating: gallery.rating,
            simple_tags: Some(gallery.tags.clone()),
            pages: gallery.page_count,
            simple_language: gallery.language.clone(),
            favorite_slot: gallery.favorite_slot,
        }
    }
}

/// Where a statement holds the `GALLERIES` columns. Lists look the names up
/// once rather than for every row.
#[derive(Clone, Copy)]
pub(crate) struct GalleryColumns {
    gid: usize,
    token: usize,
    title: usize,
    title_jpn: usize,
    thumb_key: usize,
    category: usize,
    posted: usize,
    uploader: usize,
    rating: usize,
    simple_tags: usize,
    pages: usize,
    simple_language: usize,
    favorite_slot: usize,
}

impl GalleryColumns {
    pub(crate) fn of(statement: &Statement<'_>) -> Result<Self, Corrupt> {
        let at = |name| statement.column_index(name).map_err(|_| Corrupt);
        Ok(Self {
            gid: at("GID")?,
            token: at("TOKEN")?,
            title: at("TITLE")?,
            title_jpn: at("TITLE_JPN")?,
            thumb_key: at("THUMB")?,
            category: at("CATEGORY")?,
            posted: at("POSTED")?,
            uploader: at("UPLOADER")?,
            rating: at("RATING")?,
            simple_tags: at("SIMPLE_TAGS")?,
            pages: at("PAGES")?,
            simple_language: at("SIMPLE_LANGUAGE")?,
            favorite_slot: at("FAVORITE_SLOT")?,
        })
    }

    /// Maps a row of the statement the columns were taken from.
    pub(crate) fn read(self, row: &Row<'_>) -> Result<Gallery, Corrupt> {
        Ok(Gallery {
            gid: room_values::long(row, self.gid)?,
            token: room_values::text(row, self.token)?,
            title: room_values::nullable_text(row, self.title)?,
            title_jpn: room_values::nullable_text(row, self.title_jpn)?,
            thumb_key: room_values::nullable_text(row, self.thumb_key)?,
            category: room_values::int(row, self.category)?,
            posted: room_values::nullable_text(row, self.posted)?,
            uploader: room_values::nullable_text(row, self.uploader)?,
            rating: room_values::float(row, self.rating)?,
            simple_tags: room_values::nullable_text(row, self.simple_tags)?.map(|tags| {
                tags.split(SIMPLE_TAGS_SEPARATOR)
                    .map(str::to_owned)
                    .collect()
            }),
            pages: room_values::int(row, self.pages)?,
            simple_language: room_values::nullable_text(row, self.simple_language)?,
            favorite_slot: room_values::int(row, self.favorite_slot)?,
        })
    }
}

fn gallery_row(row: &Row<'_>) -> Result<Gallery, Corrupt> {
    GalleryColumns::of(row.as_ref())?.read(row)
}

/// Maps the `GALLERIES` rows of one statement.
pub(crate) fn gallery_rows() -> impl FnMut(&Row<'_>) -> Result<Gallery, Corrupt> {
    let mut columns = None;
    move |row| {
        let found = match columns {
            Some(found) => found,
            None => *columns.insert(GalleryColumns::of(row.as_ref())?),
        };
        found.read(row)
    }
}

fn time_row(row: &Row<'_>) -> Result<TimeRecord, Corrupt> {
    Ok(TimeRecord {
        gid: room_values::long(row, "GID")?,
        time: room_values::long(row, "TIME")?,
    })
}

fn key_row(row: &Row<'_>) -> Result<(i64, String), Corrupt> {
    Ok((
        room_values::long(row, "GID")?,
        room_values::text(row, "TOKEN")?,
    ))
}

fn rows<T>(
    store: &Store,
    sql: &str,
    map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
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
    rows(store, GALLERY_LIST, gallery_rows())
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

/// `(GID, TOKEN)` of every gallery of the history, newest visit first.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn history_keys(store: &Store) -> Result<Vec<(i64, String)>, Error> {
    rows(store, HISTORY_KEYS, key_row)
}

/// `(GID, TOKEN)` of every local favorite, newest first.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn local_favorite_keys(store: &Store) -> Result<Vec<(i64, String)>, Error> {
    rows(store, LOCAL_FAVORITE_KEYS, key_row)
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
    let found = query::batched(
        store,
        "SELECT GID FROM LOCAL_FAVORITES WHERE GID IN (",
        gids,
        |row| room_values::long(row, 0),
    )?;
    Ok(found.into_iter().collect())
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
    let found = query::batched(
        store,
        "SELECT GID, IFNULL(PAGE, 0) FROM PROGRESS WHERE GID IN (",
        gids,
        |row| Ok((room_values::long(row, 0)?, room_values::int(row, 1)?)),
    )?;
    Ok(found.into_iter().collect())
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
