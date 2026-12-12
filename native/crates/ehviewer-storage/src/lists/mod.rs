//! Read-only `EhDatabase` user lists through the original Room DAO queries.
//!
//! SQL is verbatim from the Room-generated DAOs (room-compiler 2.8.4 KSP):
//! `QuickSearchDao.list()`, `FilterDao.list()` and `DownloadLabelDao.list()`.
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
const FILTER_LIST: &str = "SELECT * FROM FILTER";
const DOWNLOAD_LABEL_LIST: &str = "SELECT * FROM DOWNLOAD_LABELS ORDER BY POSITION";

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

redacted_debug!(QuickSearch, Filter, DownloadLabel);

/// `QuickSearchDao.list()`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn quick_searches(copy: &ReadOnlyCopy) -> Result<Vec<QuickSearch>, Error> {
    list(copy, QUICK_SEARCH_LIST, |row| {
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
    })
}

/// `FilterDao.list()`; no `ORDER BY`, so rows follow `SQLite`'s table scan.
///
/// # Errors
///
/// A redacted [`Error`]; an unknown mode ordinal is [`Error::Corrupt`].
pub fn filters(copy: &ReadOnlyCopy) -> Result<Vec<Filter>, Error> {
    list(copy, FILTER_LIST, |row| {
        Ok(Filter {
            mode: FilterMode::from_ordinal(room_values::int(row, "MODE")?).ok_or(Corrupt)?,
            text: room_values::text(row, "TEXT")?,
            enable: room_values::int(row, "ENABLE")? != 0,
            id: room_values::nullable_long(row, "_id")?,
        })
    })
}

/// `DownloadLabelDao.list()`.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn download_labels(copy: &ReadOnlyCopy) -> Result<Vec<DownloadLabel>, Error> {
    list(copy, DOWNLOAD_LABEL_LIST, |row| {
        Ok(DownloadLabel {
            label: room_values::text(row, "LABEL")?,
            position: room_values::int(row, "POSITION")?,
            id: room_values::nullable_long(row, "_id")?,
        })
    })
}

fn list<T>(
    copy: &ReadOnlyCopy,
    sql: &str,
    map: impl Fn(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    query::rows(copy, Database::Eh, sql, [], map)
}
