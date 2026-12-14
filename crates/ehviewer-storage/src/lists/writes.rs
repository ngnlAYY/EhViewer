//! `QuickSearchDao`, `FilterDao` and `DownloadLabelDao` writes and the `EhDB`
//! operations built from them, bound exactly like the generated adapters
//! (room-compiler 2.8.4 KSP). Each DAO method is one `BEGIN IMMEDIATE`
//! transaction through `writer`; an `EhDB` operation made of several DAO calls
//! keeps one transaction per call, like the original.

use super::{DownloadLabel, Filter, QuickSearch};
use crate::{query::Error, room_writes, writer::Writer};
use ehviewer_database::schema::Database;

const QUICK_SEARCH_INSERT: &str = "INSERT OR ABORT INTO `QUICK_SEARCH` (`_id`,`NAME`,`MODE`,`CATEGORY`,`KEYWORD`,`ADVANCE_SEARCH`,`MIN_RATING`,`PAGE_FROM`,`PAGE_TO`,`POSITION`) VALUES (?,?,?,?,?,?,?,?,?,?)";
const QUICK_SEARCH_DELETE: &str = "DELETE FROM `QUICK_SEARCH` WHERE `_id` = ?";
const QUICK_SEARCH_UPDATE: &str = "UPDATE OR ABORT `QUICK_SEARCH` SET `_id` = ?,`NAME` = ?,`MODE` = ?,`CATEGORY` = ?,`KEYWORD` = ?,`ADVANCE_SEARCH` = ?,`MIN_RATING` = ?,`PAGE_FROM` = ?,`PAGE_TO` = ?,`POSITION` = ? WHERE `_id` = ?";
const QUICK_SEARCH_FILL: &str =
    "UPDATE QUICK_SEARCH SET POSITION = POSITION - 1 WHERE POSITION > ?";
const FILTER_INSERT: &str =
    "INSERT OR ABORT INTO `FILTER` (`MODE`,`TEXT`,`ENABLE`,`_id`) VALUES (?,?,?,?)";
const FILTER_DELETE: &str = "DELETE FROM `FILTER` WHERE `_id` = ?";
const FILTER_UPDATE: &str =
    "UPDATE OR ABORT `FILTER` SET `MODE` = ?,`TEXT` = ?,`ENABLE` = ?,`_id` = ? WHERE `_id` = ?";
const DOWNLOAD_LABEL_INSERT: &str =
    "INSERT OR ABORT INTO `DOWNLOAD_LABELS` (`LABEL`,`POSITION`,`_id`) VALUES (?,?,?)";
const DOWNLOAD_LABEL_DELETE: &str = "DELETE FROM `DOWNLOAD_LABELS` WHERE `_id` = ?";
const DOWNLOAD_LABEL_UPDATE: &str =
    "UPDATE OR ABORT `DOWNLOAD_LABELS` SET `LABEL` = ?,`POSITION` = ?,`_id` = ? WHERE `_id` = ?";
const DOWNLOAD_LABEL_FILL: &str =
    "UPDATE DOWNLOAD_LABELS SET POSITION = POSITION - 1 WHERE POSITION > ?";

type QuickSearchValues<'a> = (
    Option<i64>,
    &'a str,
    i64,
    i64,
    Option<&'a str>,
    i64,
    i64,
    i64,
    i64,
    i64,
);

/// `__insertAdapterOfQuickSearch.bind`.
fn quick_search_values(search: &QuickSearch) -> QuickSearchValues<'_> {
    (
        search.id,
        &search.name,
        i64::from(search.mode),
        i64::from(search.category),
        search.keyword.as_deref(),
        i64::from(search.advance_search),
        i64::from(search.min_rating),
        i64::from(search.page_from),
        i64::from(search.page_to),
        i64::from(search.position),
    )
}

/// `__updateAdapterOfQuickSearch.bind`: every column, then `_id` again.
fn quick_search_update(search: &QuickSearch) -> impl rusqlite::Params + '_ {
    let (id, name, mode, category, keyword, advance, rating, from, to, position) =
        quick_search_values(search);
    (
        id, name, mode, category, keyword, advance, rating, from, to, position, search.id,
    )
}

/// `QuickSearchDao.insert(quickSearch)`: the new row id, or `-1` if none changed.
///
/// # Errors
///
/// [`Error::Constraint`] for an existing `_id`; nothing is written on error.
pub fn insert_quick_search(writer: &mut Writer, search: &QuickSearch) -> Result<i64, Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::insert_returning_id(
            connection,
            QUICK_SEARCH_INSERT,
            quick_search_values(search),
        )
    })
}

/// `QuickSearchDao.insert(quickSearchList)`: every row or none.
///
/// # Errors
///
/// As [`insert_quick_search`].
pub fn insert_quick_searches(writer: &mut Writer, searches: &[QuickSearch]) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::each(
            connection,
            QUICK_SEARCH_INSERT,
            searches.iter().map(quick_search_values),
        )
    })
}

/// `QuickSearchDao.delete(quickSearch)`: by `_id`; a missing id deletes nothing.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_quick_search(writer: &mut Writer, search: &QuickSearch) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::one(connection, QUICK_SEARCH_DELETE, [search.id])
    })
}

/// `QuickSearchDao.update(quickSearchList)`: each row by its `_id`.
///
/// # Errors
///
/// [`Error::Constraint`] when an update collides; nothing is written on error.
pub fn update_quick_searches(writer: &mut Writer, searches: &[QuickSearch]) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::each(
            connection,
            QUICK_SEARCH_UPDATE,
            searches.iter().map(quick_search_update),
        )
    })
}

/// `QuickSearchDao.fill(position)`: close the gap after `position`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn fill_quick_search_positions(writer: &mut Writer, position: i32) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::one(connection, QUICK_SEARCH_FILL, [i64::from(position)])
    })
}

/// `EhDB.deleteQuickSearch`: delete, then fill its position, in two transactions.
///
/// # Errors
///
/// As [`delete_quick_search`]; a failed delete skips the fill.
pub fn remove_quick_search(writer: &mut Writer, search: &QuickSearch) -> Result<(), Error> {
    delete_quick_search(writer, search)?;
    fill_quick_search_positions(writer, search.position)
}

/// `__insertAdapterOfFilter.bind`.
fn filter_values(filter: &Filter) -> (i64, &str, i64, Option<i64>) {
    (
        filter.mode.field(),
        &filter.text,
        i64::from(filter.enable),
        filter.id,
    )
}

/// `FilterDao.insert(t)`: the new row id, or `-1` if none changed.
///
/// # Errors
///
/// [`Error::Constraint`] for an existing `_id`; nothing is written on error.
pub fn insert_filter(writer: &mut Writer, filter: &Filter) -> Result<i64, Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::insert_returning_id(connection, FILTER_INSERT, filter_values(filter))
    })
}

/// `FilterDao.insert(filters)`: every row or none.
///
/// # Errors
///
/// As [`insert_filter`].
pub fn insert_filters(writer: &mut Writer, filters: &[Filter]) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::each(connection, FILTER_INSERT, filters.iter().map(filter_values))
    })
}

/// `FilterDao.delete(filter)` (`EhDB.deleteFilter`): by `_id`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_filter(writer: &mut Writer, filter: &Filter) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::one(connection, FILTER_DELETE, [filter.id])
    })
}

/// `FilterDao.update(filter)` (`EhDB.updateFilter`): by `_id`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn update_filter(writer: &mut Writer, filter: &Filter) -> Result<(), Error> {
    let (mode, text, enable, id) = filter_values(filter);
    writer.write(Database::Eh, |connection| {
        room_writes::one(
            connection,
            FILTER_UPDATE,
            (mode, text, enable, id, filter.id),
        )
    })
}

/// `EhDB.addFilter`: insert unless `FilterDao.load(text, mode)` finds a row; any
/// load failure counts as no row, like `runCatching`. Returns the inserted
/// filter with its new id, or `None` when one already existed.
///
/// # Errors
///
/// As [`insert_filter`].
pub fn add_filter(writer: &mut Writer, filter: &Filter) -> Result<Option<Filter>, Error> {
    let mode = i32::try_from(filter.mode.field()).unwrap_or_default();
    if let Ok(Some(_)) = super::filter(writer, &filter.text, mode) {
        return Ok(None);
    }
    let fresh = Filter {
        id: None,
        ..filter.clone()
    };
    let id = insert_filter(writer, &fresh)?;
    Ok(Some(Filter {
        id: Some(id),
        ..fresh
    }))
}

/// `__insertAdapterOfDownloadLabel.bind`.
fn download_label_values(label: &DownloadLabel) -> (&str, i64, Option<i64>) {
    (&label.label, i64::from(label.position), label.id)
}

/// `__updateAdapterOfDownloadLabel.bind`: every column, then `_id` again.
fn download_label_update(label: &DownloadLabel) -> (&str, i64, Option<i64>, Option<i64>) {
    (&label.label, i64::from(label.position), label.id, label.id)
}

/// `DownloadLabelDao.insert(downloadLabel)`: the new row id, or `-1` if none changed.
///
/// # Errors
///
/// [`Error::Constraint`] for an existing `_id` or `LABEL` (unique index);
/// nothing is written on error.
pub fn insert_download_label(writer: &mut Writer, label: &DownloadLabel) -> Result<i64, Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::insert_returning_id(
            connection,
            DOWNLOAD_LABEL_INSERT,
            download_label_values(label),
        )
    })
}

/// `DownloadLabelDao.insert(downloadLabels)`: every row or none.
///
/// # Errors
///
/// As [`insert_download_label`].
pub fn insert_download_labels(writer: &mut Writer, labels: &[DownloadLabel]) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::each(
            connection,
            DOWNLOAD_LABEL_INSERT,
            labels.iter().map(download_label_values),
        )
    })
}

/// `DownloadLabelDao.delete(downloadLabel)`: by `_id`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_download_label(writer: &mut Writer, label: &DownloadLabel) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::one(connection, DOWNLOAD_LABEL_DELETE, [label.id])
    })
}

/// `DownloadLabelDao.update(downloadLabels)` (and the single-row `update`):
/// each row by its `_id`.
///
/// # Errors
///
/// [`Error::Constraint`] when a label collides; nothing is written on error.
pub fn update_download_labels(writer: &mut Writer, labels: &[DownloadLabel]) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::each(
            connection,
            DOWNLOAD_LABEL_UPDATE,
            labels.iter().map(download_label_update),
        )
    })
}

/// `DownloadLabelDao.fill(position)`: close the gap after `position`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn fill_download_label_positions(writer: &mut Writer, position: i32) -> Result<(), Error> {
    writer.write(Database::Eh, |connection| {
        room_writes::one(connection, DOWNLOAD_LABEL_FILL, [i64::from(position)])
    })
}

/// `EhDB.addDownloadLabel`: insert without the caller's id and return the label
/// with the new one.
///
/// # Errors
///
/// As [`insert_download_label`].
pub fn add_download_label(
    writer: &mut Writer,
    label: &DownloadLabel,
) -> Result<DownloadLabel, Error> {
    let fresh = DownloadLabel {
        id: None,
        ..label.clone()
    };
    let id = insert_download_label(writer, &fresh)?;
    Ok(DownloadLabel {
        id: Some(id),
        ..fresh
    })
}

/// `EhDB.removeDownloadLabel`: delete, then fill its position, in two transactions.
///
/// # Errors
///
/// As [`delete_download_label`]; a failed delete skips the fill.
pub fn remove_download_label(writer: &mut Writer, label: &DownloadLabel) -> Result<(), Error> {
    delete_download_label(writer, label)?;
    fill_download_label_positions(writer, label.position)
}
