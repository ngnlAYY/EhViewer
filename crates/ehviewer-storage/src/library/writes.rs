//! `GalleryDao`, `HistoryDao`, `LocalFavoritesDao` and `ProgressDao` writes and
//! the `EhDB` operations built from them.
//!
//! Statements and bindings are verbatim from the generated adapters (room-compiler
//! 2.8.4 KSP); every DAO call is one `BEGIN IMMEDIATE` transaction through
//! `writer`, and an `EhDB` operation made of several calls keeps one
//! transaction per call, so a later failure leaves earlier calls committed like
//! the original. Foreign keys are on: `HISTORY`, `LOCAL_FAVORITES` and
//! `DOWNLOADS` keep their gallery (`NO ACTION`) and `PROGRESS` follows it
//! (`ON DELETE CASCADE`). Times are supplied by the caller where the original
//! reads `Clock.System`.

use super::{Gallery, Progress, SIMPLE_TAGS_SEPARATOR, TimeRecord};
use crate::{query::Error, room_writes, writer::Writer};
use ehviewer_database::schema::Database;
use rusqlite::Connection;

const GALLERY_INSERT_OR_IGNORE: &str = "INSERT OR IGNORE INTO `GALLERIES` (`GID`,`TOKEN`,`TITLE`,`TITLE_JPN`,`THUMB`,`CATEGORY`,`POSTED`,`UPLOADER`,`RATING`,`SIMPLE_TAGS`,`PAGES`,`SIMPLE_LANGUAGE`,`FAVORITE_SLOT`) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)";
const GALLERY_DELETE: &str = "DELETE FROM `GALLERIES` WHERE `GID` = ?";
const GALLERY_UPDATE: &str = "UPDATE OR ABORT `GALLERIES` SET `GID` = ?,`TOKEN` = ?,`TITLE` = ?,`TITLE_JPN` = ?,`THUMB` = ?,`CATEGORY` = ?,`POSTED` = ?,`UPLOADER` = ?,`RATING` = ?,`SIMPLE_TAGS` = ?,`PAGES` = ?,`SIMPLE_LANGUAGE` = ?,`FAVORITE_SLOT` = ? WHERE `GID` = ?";
const GALLERY_UPSERT_INSERT: &str = "INSERT INTO `GALLERIES` (`GID`,`TOKEN`,`TITLE`,`TITLE_JPN`,`THUMB`,`CATEGORY`,`POSTED`,`UPLOADER`,`RATING`,`SIMPLE_TAGS`,`PAGES`,`SIMPLE_LANGUAGE`,`FAVORITE_SLOT`) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)";
const GALLERY_UPSERT_UPDATE: &str = "UPDATE `GALLERIES` SET `GID` = ?,`TOKEN` = ?,`TITLE` = ?,`TITLE_JPN` = ?,`THUMB` = ?,`CATEGORY` = ?,`POSTED` = ?,`UPLOADER` = ?,`RATING` = ?,`SIMPLE_TAGS` = ?,`PAGES` = ?,`SIMPLE_LANGUAGE` = ?,`FAVORITE_SLOT` = ? WHERE `GID` = ?";
const GALLERY_DELETE_BY_KEY: &str = "DELETE FROM GALLERIES WHERE GID = ?";
const HISTORY_INSERT_OR_IGNORE: &str =
    "INSERT OR IGNORE INTO `HISTORY` (`GID`,`TIME`) VALUES (?,?)";
const HISTORY_UPSERT_INSERT: &str = "INSERT INTO `HISTORY` (`GID`,`TIME`) VALUES (?,?)";
const HISTORY_UPSERT_UPDATE: &str = "UPDATE `HISTORY` SET `GID` = ?,`TIME` = ? WHERE `GID` = ?";
const HISTORY_DELETE_BY_KEY: &str = "DELETE FROM HISTORY WHERE GID = ?";
const HISTORY_DELETE_ALL: &str = "DELETE FROM HISTORY";
const LOCAL_FAVORITE_INSERT_OR_IGNORE: &str =
    "INSERT OR IGNORE INTO `LOCAL_FAVORITES` (`GID`,`TIME`) VALUES (?,?)";
const LOCAL_FAVORITE_UPSERT_INSERT: &str =
    "INSERT INTO `LOCAL_FAVORITES` (`GID`,`TIME`) VALUES (?,?)";
const LOCAL_FAVORITE_UPSERT_UPDATE: &str =
    "UPDATE `LOCAL_FAVORITES` SET `GID` = ?,`TIME` = ? WHERE `GID` = ?";
const LOCAL_FAVORITE_DELETE_BY_KEY: &str = "DELETE FROM LOCAL_FAVORITES WHERE GID = ?";
const PROGRESS_INSERT_OR_IGNORE: &str =
    "INSERT OR IGNORE INTO `PROGRESS` (`GID`,`PAGE`) VALUES (?,?)";
const PROGRESS_UPSERT_INSERT: &str = "INSERT INTO `PROGRESS` (`GID`,`PAGE`) VALUES (?,?)";
const PROGRESS_UPSERT_UPDATE: &str = "UPDATE `PROGRESS` SET `GID` = ?,`PAGE` = ? WHERE `GID` = ?";
const PROGRESS_DELETE_ALL: &str = "DELETE FROM PROGRESS";

/// The thirteen `GalleryEntity` columns in adapter order.
type GalleryValues<'a> = (
    i64,
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    i64,
    Option<&'a str>,
    Option<&'a str>,
    f64,
    Option<String>,
    i64,
    Option<&'a str>,
    i64,
);

/// The insert binding followed by `GID` again for `WHERE`.
type GalleryUpdate<'a> = (
    i64,
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    i64,
    Option<&'a str>,
    Option<&'a str>,
    f64,
    Option<String>,
    i64,
    Option<&'a str>,
    i64,
    i64,
);

/// `bind` of every `GalleryEntity` adapter: `rating.toDouble()` and
/// `SimpleTagsConverter.toString` (`joinToString()`).
fn gallery_values(gallery: &Gallery) -> GalleryValues<'_> {
    (
        gallery.gid,
        &gallery.token,
        gallery.title.as_deref(),
        gallery.title_jpn.as_deref(),
        gallery.thumb_key.as_deref(),
        i64::from(gallery.category),
        gallery.posted.as_deref(),
        gallery.uploader.as_deref(),
        f64::from(gallery.rating),
        gallery
            .simple_tags
            .as_ref()
            .map(|tags| tags.join(SIMPLE_TAGS_SEPARATOR)),
        i64::from(gallery.pages),
        gallery.simple_language.as_deref(),
        i64::from(gallery.favorite_slot),
    )
}

fn gallery_update(gallery: &Gallery) -> GalleryUpdate<'_> {
    let (
        gid,
        token,
        title,
        title_jpn,
        thumb,
        category,
        posted,
        uploader,
        rating,
        tags,
        pages,
        language,
        slot,
    ) = gallery_values(gallery);
    (
        gid,
        token,
        title,
        title_jpn,
        thumb,
        category,
        posted,
        uploader,
        rating,
        tags,
        pages,
        language,
        slot,
        gallery.gid,
    )
}

fn time_values(record: &TimeRecord) -> (i64, i64) {
    (record.gid, record.time)
}

fn time_update(record: &TimeRecord) -> (i64, i64, i64) {
    (record.gid, record.time, record.gid)
}

fn progress_values(progress: &Progress) -> (i64, i64) {
    (progress.gid, i64::from(progress.page))
}

fn progress_update(progress: &Progress) -> (i64, i64, i64) {
    (progress.gid, i64::from(progress.page), progress.gid)
}

fn eh<T>(
    writer: &mut Writer,
    body: impl FnOnce(&Connection) -> Result<T, Error>,
) -> Result<T, Error> {
    writer.write(Database::Eh, body)
}

/// `GalleryDao.insertOrIgnore(galleryInfoList)`: existing `GID`s are skipped;
/// any other failure writes nothing.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn insert_or_ignore_galleries(writer: &mut Writer, galleries: &[Gallery]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            GALLERY_INSERT_OR_IGNORE,
            galleries.iter().map(gallery_values),
        )
    })
}

/// `GalleryDao.update(galleryInfo)`: by `GID`; a missing row changes nothing.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn update_gallery(writer: &mut Writer, gallery: &Gallery) -> Result<(), Error> {
    update_galleries(writer, std::slice::from_ref(gallery))
}

/// `GalleryDao.update(galleryInfoList)` (`EhDB.updateGalleryInfo`): every row or none.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn update_galleries(writer: &mut Writer, galleries: &[Gallery]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            GALLERY_UPDATE,
            galleries.iter().map(gallery_update),
        )
    })
}

/// `GalleryDao.upsert(galleryInfo)` (`EhDB.putGalleryInfo`).
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn put_gallery(writer: &mut Writer, gallery: &Gallery) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::upsert(
            connection,
            (GALLERY_UPSERT_INSERT, gallery_values(gallery)),
            (GALLERY_UPSERT_UPDATE, gallery_update(gallery)),
        )
    })
}

/// `GalleryDao.delete(galleryInfo)`: by `GID`.
///
/// # Errors
///
/// [`Error::Constraint`] while history, a local favorite or a download still
/// references the gallery; nothing is written on error.
pub fn delete_gallery(writer: &mut Writer, gallery: &Gallery) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, GALLERY_DELETE, [gallery.gid])
    })
}

/// `GalleryDao.deleteByKey(gid)`.
///
/// # Errors
///
/// As [`delete_gallery`].
pub fn delete_gallery_by_key(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, GALLERY_DELETE_BY_KEY, [gid])
    })
}

/// `EhDB.deleteGalleryInfo`: `runCatching { delete }`, so a gallery another
/// table still references (or any other failure) is silently kept.
pub(crate) fn try_delete_gallery(writer: &mut Writer, gid: i64) {
    let _kept = eh(writer, |connection| {
        room_writes::one(connection, GALLERY_DELETE, [gid])
    });
}

/// `EhDB.updateFavoriteSlot`: `GalleryDao.load`, then `update` with the new
/// slot when the gallery exists.
///
/// # Errors
///
/// A redacted [`Error`] from either call.
pub fn update_favorite_slot(writer: &mut Writer, gid: i64, slot: i32) -> Result<(), Error> {
    match super::gallery(writer, gid)? {
        Some(gallery) => update_gallery(
            writer,
            &Gallery {
                favorite_slot: slot,
                ..gallery
            },
        ),
        None => Ok(()),
    }
}

/// `HistoryDao.insertOrIgnore(historyInfoList)`.
///
/// # Errors
///
/// [`Error::Constraint`] for a gallery that does not exist (`OR IGNORE` does
/// not cover foreign keys); nothing is written on error.
pub fn insert_or_ignore_history(writer: &mut Writer, records: &[TimeRecord]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            HISTORY_INSERT_OR_IGNORE,
            records.iter().map(time_values),
        )
    })
}

/// `HistoryDao.upsert(historyInfo)`.
///
/// # Errors
///
/// As [`insert_or_ignore_history`].
pub fn upsert_history(writer: &mut Writer, record: &TimeRecord) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::upsert(
            connection,
            (HISTORY_UPSERT_INSERT, time_values(record)),
            (HISTORY_UPSERT_UPDATE, time_update(record)),
        )
    })
}

/// `HistoryDao.deleteByKey(gid)`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_history_by_key(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, HISTORY_DELETE_BY_KEY, [gid])
    })
}

/// `HistoryDao.deleteAll()`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_all_history(writer: &mut Writer) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, HISTORY_DELETE_ALL, [])
    })
}

/// `EhDB.putHistoryInfo`: `putGalleryInfo`, then `HistoryDao.upsert` at `time`.
///
/// # Errors
///
/// A redacted [`Error`]; a failed history write keeps the gallery.
pub fn put_history(writer: &mut Writer, gallery: &Gallery, time: i64) -> Result<(), Error> {
    put_gallery(writer, gallery)?;
    upsert_history(
        writer,
        &TimeRecord {
            gid: gallery.gid,
            time,
        },
    )
}

/// `EhDB.deleteHistoryInfo`: `deleteByKey`, then `deleteGalleryInfo`.
///
/// # Errors
///
/// A redacted [`Error`] from the history delete only.
pub fn delete_history(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    delete_history_by_key(writer, gid)?;
    try_delete_gallery(writer, gid);
    Ok(())
}

/// `EhDB.clearHistoryInfo`: `HistoryDao.list()`, `deleteAll()`, then
/// `runCatching { GalleryDao.deleteByKey }` for each listed gallery.
///
/// # Errors
///
/// A redacted [`Error`] from the list or `deleteAll`.
pub fn clear_history(writer: &mut Writer) -> Result<(), Error> {
    let listed = super::history(writer)?;
    delete_all_history(writer)?;
    for record in listed {
        let _kept = delete_gallery_by_key(writer, record.gid);
    }
    Ok(())
}

/// `LocalFavoritesDao.insertOrIgnore(localFavorites)`.
///
/// # Errors
///
/// As [`insert_or_ignore_history`].
pub fn insert_or_ignore_local_favorites(
    writer: &mut Writer,
    records: &[TimeRecord],
) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            LOCAL_FAVORITE_INSERT_OR_IGNORE,
            records.iter().map(time_values),
        )
    })
}

/// `LocalFavoritesDao.upsert(t)`.
///
/// # Errors
///
/// As [`insert_or_ignore_history`].
pub fn upsert_local_favorite(writer: &mut Writer, record: &TimeRecord) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::upsert(
            connection,
            (LOCAL_FAVORITE_UPSERT_INSERT, time_values(record)),
            (LOCAL_FAVORITE_UPSERT_UPDATE, time_update(record)),
        )
    })
}

/// `LocalFavoritesDao.deleteByKey(gid)`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_local_favorite_by_key(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, LOCAL_FAVORITE_DELETE_BY_KEY, [gid])
    })
}

/// `EhDB.putLocalFavorites(galleryInfo)`: `putGalleryInfo`, then
/// `LocalFavoritesDao.upsert` at `time`.
///
/// # Errors
///
/// A redacted [`Error`]; a failed favorite write keeps the gallery.
pub fn put_local_favorite(writer: &mut Writer, gallery: &Gallery, time: i64) -> Result<(), Error> {
    put_gallery(writer, gallery)?;
    upsert_local_favorite(
        writer,
        &TimeRecord {
            gid: gallery.gid,
            time,
        },
    )
}

/// `EhDB.putLocalFavorites(galleryInfoList)`: one [`put_local_favorite`] per
/// gallery, each at a fresh `now()` like `LocalFavoriteInfo`'s default.
///
/// # Errors
///
/// The first failure; earlier galleries stay written.
pub fn put_local_favorites(
    writer: &mut Writer,
    galleries: &[Gallery],
    mut now: impl FnMut() -> i64,
) -> Result<(), Error> {
    galleries
        .iter()
        .try_for_each(|gallery| put_local_favorite(writer, gallery, now()))
}

/// `EhDB.removeLocalFavorites(galleryInfo)`: `deleteByKey`, then
/// `deleteGalleryInfo`.
///
/// # Errors
///
/// A redacted [`Error`] from the favorite delete only.
pub fn remove_local_favorite(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    delete_local_favorite_by_key(writer, gid)?;
    try_delete_gallery(writer, gid);
    Ok(())
}

/// `EhDB.removeLocalFavorites(galleryInfoList)`: one [`remove_local_favorite`]
/// per gallery.
///
/// # Errors
///
/// The first failure; earlier galleries stay removed.
pub fn remove_local_favorites(writer: &mut Writer, gids: &[i64]) -> Result<(), Error> {
    gids.iter()
        .try_for_each(|&gid| remove_local_favorite(writer, gid))
}

/// `ProgressDao.insertOrIgnore(progress)`.
///
/// # Errors
///
/// As [`insert_or_ignore_history`].
pub fn insert_or_ignore_progress(writer: &mut Writer, progress: &[Progress]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            PROGRESS_INSERT_OR_IGNORE,
            progress.iter().map(progress_values),
        )
    })
}

/// `ProgressDao.upsert(progress)` (`EhDB.putReadProgress`).
///
/// # Errors
///
/// As [`insert_or_ignore_history`].
pub fn put_read_progress(writer: &mut Writer, progress: &Progress) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::upsert(
            connection,
            (PROGRESS_UPSERT_INSERT, progress_values(progress)),
            (PROGRESS_UPSERT_UPDATE, progress_update(progress)),
        )
    })
}

/// `ProgressDao.deleteAll()` (`EhDB.clearProgressInfo`).
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn clear_progress(writer: &mut Writer) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, PROGRESS_DELETE_ALL, [])
    })
}
