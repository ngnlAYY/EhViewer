//! `EhDatabase` user lists: quick searches, filters and download labels.
//!
//! Rows map by column name. Writes run through `writer`, one `BEGIN IMMEDIATE`
//! transaction per call; the compound operations (`remove_quick_search`,
//! `add_download_label`, `remove_download_label`, `add_filter`) are one
//! transaction per statement they run. Queries run only on a store identified as
//! the current `EhDatabase` version. Errors ([`query::Error`]) and `Debug` never
//! carry stored values.

use crate::{
    query::{self, Error, Store, redacted_debug},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use ehviewer_domain::gallery_filter::Mode;
use rusqlite::Row;

const QUICK_SEARCH_LIST: &str = "SELECT * FROM QUICK_SEARCH ORDER BY POSITION";
const FILTER_LIST: &str = "SELECT * FROM FILTER";
const FILTER_LOAD: &str = "SELECT * FROM FILTER WHERE TEXT = ? AND MODE = ?";
const DOWNLOAD_LABEL_LIST: &str = "SELECT * FROM DOWNLOAD_LABELS ORDER BY POSITION";

/// One `QUICK_SEARCH` row.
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

/// One `FILTER` row.
#[derive(Clone, Eq, PartialEq)]
pub struct Filter {
    /// `MODE`.
    pub mode: Mode,
    /// `TEXT`.
    pub text: String,
    /// `ENABLE`: any non-zero low 32 bits.
    pub enable: bool,
    /// `_id`.
    pub id: Option<i64>,
}

/// One `DOWNLOAD_LABELS` row.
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

mod writes;
pub use writes::{
    add_download_label, add_filter, delete_download_label, delete_filter, delete_quick_search,
    fill_download_label_positions, fill_quick_search_positions, insert_download_label,
    insert_filter, insert_quick_search, insert_quick_searches, remove_download_label,
    remove_quick_search, update_download_labels, update_filter, update_quick_searches,
};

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
        mode: Mode::try_from(room_values::int(row, "MODE")?).map_err(|_| Corrupt)?,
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

/// All quick searches.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn quick_searches(store: &Store) -> Result<Vec<QuickSearch>, Error> {
    list(store, QUICK_SEARCH_LIST, quick_search_row)
}

/// All filters; there is no `ORDER BY`, so rows follow `SQLite`'s table scan.
///
/// # Errors
///
/// A redacted [`Error`]; an unknown mode ordinal is [`Error::Corrupt`].
pub fn filters(store: &Store) -> Result<Vec<Filter>, Error> {
    list(store, FILTER_LIST, filter_row)
}

/// The first filter in table-scan order with exactly
/// this text and raw mode ordinal.
///
/// # Errors
///
/// A redacted [`Error`]; an unknown stored mode ordinal is [`Error::Corrupt`].
pub fn filter(store: &Store, text: &str, mode: i32) -> Result<Option<Filter>, Error> {
    query::first(
        store,
        Database::Eh,
        FILTER_LOAD,
        (text, i64::from(mode)),
        filter_row,
    )
}

/// All download labels.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn download_labels(store: &Store) -> Result<Vec<DownloadLabel>, Error> {
    list(store, DOWNLOAD_LABEL_LIST, download_label_row)
}

fn list<T>(
    store: &Store,
    sql: &str,
    map: impl Fn(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    query::rows(store, Database::Eh, sql, [], map)
}
