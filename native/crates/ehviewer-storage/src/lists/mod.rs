//! Read-only `EhDatabase` user lists through the original Room DAO queries.
//!
//! SQL is verbatim from the Room-generated DAOs (room-compiler 2.8.4 KSP):
//! `QuickSearchDao.list()` and `list(offset, limit)`, `FilterDao.list()` and
//! `load(text, mode)`, `DownloadLabelDao.list()`, `list(offset, limit)` and
//! `search()` (ICU `LIKE`, see `suggestions`).
//! Rows map by column name exactly like the generated code. Queries run only on
//! a copy identified as the current `EhDatabase` version, as Room runs DAOs only
//! after migrating. Errors ([`query::Error`]) and `Debug` never carry stored
//! values.

use crate::{
    inspection::ReadOnlyCopy,
    query::{self, Error, redacted_debug},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use rusqlite::Row;

const QUICK_SEARCH_LIST: &str = "SELECT * FROM QUICK_SEARCH ORDER BY POSITION";
const QUICK_SEARCH_PAGE: &str = "SELECT * FROM QUICK_SEARCH ORDER BY POSITION LIMIT ? OFFSET ?";
const FILTER_LIST: &str = "SELECT * FROM FILTER";
const FILTER_LOAD: &str = "SELECT * FROM FILTER WHERE TEXT = ? AND MODE = ?";
const DOWNLOAD_LABEL_LIST: &str = "SELECT * FROM DOWNLOAD_LABELS ORDER BY POSITION";
const DOWNLOAD_LABEL_PAGE: &str =
    "SELECT * FROM DOWNLOAD_LABELS ORDER BY POSITION LIMIT ? OFFSET ?";
const DOWNLOAD_LABEL_SEARCH: &str =
    "SELECT LABEL FROM DOWNLOAD_LABELS WHERE LABEL LIKE ? ORDER BY POSITION LIMIT ?";

/// One `QUICK_SEARCH` row (`com.ehviewer.core.database.model.QuickSearch`).
#[derive(Clone, Eq, PartialEq)]
pub struct QuickSearch {
    /// `_id`.
    pub id: Option<i64>,
    /// `NAME`.
    pub name: String,
    /// `MODE`.
    pub mode: i32,
    /// `CATEGORY`.
    pub category: i32,
    /// `KEYWORD`.
    pub keyword: Option<String>,
    /// `ADVANCE_SEARCH`.
    pub advance_search: i32,
    /// `MIN_RATING`.
    pub min_rating: i32,
    /// `PAGE_FROM`.
    pub page_from: i32,
    /// `PAGE_TO`.
    pub page_to: i32,
    /// `POSITION`.
    pub position: i32,
}

/// `FilterMode`; `FilterModeConverter` maps `MODE` by ordinal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilterMode {
    /// 0.
    Title,
    /// 1.
    Uploader,
    /// 2.
    Tag,
    /// 3.
    TagNamespace,
    /// 4.
    Commenter,
    /// 5.
    Comment,
}

impl FilterMode {
    const ENTRIES: [Self; 6] = [
        Self::Title,
        Self::Uploader,
        Self::Tag,
        Self::TagNamespace,
        Self::Commenter,
        Self::Comment,
    ];

    /// `FilterMode.entries[mode]`; Room throws where this is `None`.
    fn from_ordinal(mode: i32) -> Option<Self> {
        usize::try_from(mode)
            .ok()
            .and_then(|index| Self::ENTRIES.get(index).copied())
    }
}

/// One `FILTER` row (`com.ehviewer.core.database.model.Filter`).
#[derive(Clone, Eq, PartialEq)]
pub struct Filter {
    /// `MODE`.
    pub mode: FilterMode,
    /// `TEXT`.
    pub text: String,
    /// `ENABLE`: `getLong(..).toInt() != 0`.
    pub enable: bool,
    /// `_id`.
    pub id: Option<i64>,
}

/// One `DOWNLOAD_LABELS` row (`com.ehviewer.core.database.model.DownloadLabel`).
#[derive(Clone, Eq, PartialEq)]
pub struct DownloadLabel {
    /// `LABEL`.
    pub label: String,
    /// `POSITION`.
    pub position: i32,
    /// `_id`.
    pub id: Option<i64>,
}

/// One `DownloadLabelDao.search` result.
#[derive(Clone, Eq, PartialEq)]
pub struct LabelMatch {
    /// `LABEL`.
    pub label: String,
}

redacted_debug!(QuickSearch, Filter, DownloadLabel, LabelMatch);

fn quick_search_row(row: &Row<'_>) -> Result<QuickSearch, Corrupt> {
    Ok(QuickSearch {
        id: room_values::nullable_long(row, "_id")?,
        name: room_values::text(row, "NAME")?,
        mode: room_values::int(row, "MODE")?,
        category: room_values::int(row, "CATEGORY")?,
        keyword: room_values::nullable_text(row, "KEYWORD")?,
        advance_search: room_values::int(row, "ADVANCE_SEARCH")?,
        min_rating: room_values::int(row, "MIN_RATING")?,
        page_from: room_values::int(row, "PAGE_FROM")?,
        page_to: room_values::int(row, "PAGE_TO")?,
        position: room_values::int(row, "POSITION")?,
    })
}

fn filter_row(row: &Row<'_>) -> Result<Filter, Corrupt> {
    Ok(Filter {
        mode: FilterMode::from_ordinal(room_values::int(row, "MODE")?).ok_or(Corrupt)?,
        text: room_values::text(row, "TEXT")?,
        enable: room_values::int(row, "ENABLE")? != 0,
        id: room_values::nullable_long(row, "_id")?,
    })
}

fn download_label_row(row: &Row<'_>) -> Result<DownloadLabel, Corrupt> {
    Ok(DownloadLabel {
        label: room_values::text(row, "LABEL")?,
        position: room_values::int(row, "POSITION")?,
        id: room_values::nullable_long(row, "_id")?,
    })
}

/// `QuickSearchDao.list()`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn quick_searches(copy: &ReadOnlyCopy) -> Result<Vec<QuickSearch>, Error> {
    list(copy, QUICK_SEARCH_LIST, quick_search_row)
}

/// `QuickSearchDao.list(offset, limit)`: limit then offset bound as longs, so a
/// negative limit is unbounded and a negative offset starts at the first row.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn quick_searches_page(
    copy: &ReadOnlyCopy,
    offset: i32,
    limit: i32,
) -> Result<Vec<QuickSearch>, Error> {
    page(copy, QUICK_SEARCH_PAGE, offset, limit, quick_search_row)
}

/// `FilterDao.list()`; no `ORDER BY`, so rows follow `SQLite`'s table scan.
///
/// # Errors
///
/// A redacted [`Error`]; an unknown mode ordinal is [`Error::Corrupt`].
pub fn filters(copy: &ReadOnlyCopy) -> Result<Vec<Filter>, Error> {
    list(copy, FILTER_LIST, filter_row)
}

/// `FilterDao.load(text, mode)`: the first row in table-scan order with exactly
/// this text and raw mode ordinal.
///
/// # Errors
///
/// A redacted [`Error`]; an unknown stored mode ordinal is [`Error::Corrupt`].
pub fn filter(copy: &ReadOnlyCopy, text: &str, mode: i32) -> Result<Option<Filter>, Error> {
    query::first(
        copy,
        Database::Eh,
        FILTER_LOAD,
        (text, i64::from(mode)),
        filter_row,
    )
}

/// `DownloadLabelDao.list()`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn download_labels(copy: &ReadOnlyCopy) -> Result<Vec<DownloadLabel>, Error> {
    list(copy, DOWNLOAD_LABEL_LIST, download_label_row)
}

/// `DownloadLabelDao.list(offset, limit)`, bound like [`quick_searches_page`].
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn download_labels_page(
    copy: &ReadOnlyCopy,
    offset: i32,
    limit: i32,
) -> Result<Vec<DownloadLabel>, Error> {
    page(copy, DOWNLOAD_LABEL_PAGE, offset, limit, download_label_row)
}

/// `DownloadLabelDao.search(pattern, limit)`: `pattern` is a full `LIKE` pattern
/// evaluated like Android's ICU `LIKE`; a negative limit is unbounded.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn search_download_labels(
    copy: &ReadOnlyCopy,
    pattern: &str,
    limit: i32,
) -> Result<Vec<LabelMatch>, Error> {
    query::rows(
        copy,
        Database::Eh,
        DOWNLOAD_LABEL_SEARCH,
        (pattern, i64::from(limit)),
        |row| {
            Ok(LabelMatch {
                label: room_values::text(row, 0)?,
            })
        },
    )
}

fn list<T>(
    copy: &ReadOnlyCopy,
    sql: &str,
    map: impl Fn(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    query::rows(copy, Database::Eh, sql, [], map)
}

fn page<T>(
    copy: &ReadOnlyCopy,
    sql: &str,
    offset: i32,
    limit: i32,
    map: impl Fn(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    let bound = [i64::from(limit), i64::from(offset)];
    query::rows(copy, Database::Eh, sql, bound, map)
}
