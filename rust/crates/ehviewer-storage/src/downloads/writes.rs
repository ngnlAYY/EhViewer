//! Download, artist and directory name writes, and the compound operations built
//! from them.
//!
//! One `BEGIN IMMEDIATE` transaction per single write through `writer`. Foreign
//! keys are on: a download needs its gallery and a stored label
//! (`DOWNLOAD_LABELS.LABEL`, `ON UPDATE CASCADE ON DELETE SET NULL`), artists need
//! their download and go with it (`ON DELETE CASCADE`), and a download keeps its
//! gallery (`NO ACTION`). `DOWNLOAD_DIRNAME` has no key.

use super::{Dirname, Download, DownloadInfo};
use crate::{
    library::{self, try_delete_galleries},
    query::{Error, redacted_debug},
    room_writes,
    writer::Writer,
};
use ehviewer_database::schema::Database;
use rusqlite::Connection;

const DOWNLOAD_DELETE: &str = "DELETE FROM `DOWNLOADS` WHERE `GID` = ?";
const DOWNLOAD_UPDATE: &str = "UPDATE OR ABORT `DOWNLOADS` SET `STATE` = ?2,`LEGACY` = ?3,`TIME` = ?4,`LABEL` = ?5 WHERE `GID` = ?1";
const DOWNLOAD_UPSERT: &str = "INSERT INTO `DOWNLOADS` (`GID`,`STATE`,`LEGACY`,`TIME`,`LABEL`) VALUES (?,?,?,?,?) ON CONFLICT(`GID`) DO UPDATE SET `STATE` = excluded.`STATE`,`LEGACY` = excluded.`LEGACY`,`TIME` = excluded.`TIME`,`LABEL` = excluded.`LABEL`";
const ARTIST_INSERT_OR_IGNORE: &str =
    "INSERT OR IGNORE INTO `DOWNLOAD_ARTISTS` (`GID`,`ARTIST`) VALUES (?,?)";
const ARTIST_DELETE_BY_GID: &str = "DELETE FROM DOWNLOAD_ARTISTS WHERE GID = ?";
const DIRNAME_INSERT_OR_IGNORE: &str =
    "INSERT OR IGNORE INTO `DOWNLOAD_DIRNAME` (`GID`,`DIRNAME`) VALUES (?,?)";
const DIRNAME_UPSERT: &str = "INSERT INTO `DOWNLOAD_DIRNAME` (`GID`,`DIRNAME`) VALUES (?,?) ON CONFLICT(`GID`) DO UPDATE SET `DIRNAME` = excluded.`DIRNAME`";
const DIRNAME_DELETE_BY_KEY: &str = "DELETE FROM DOWNLOAD_DIRNAME WHERE GID = ?";

/// One `DOWNLOAD_ARTISTS` row.
#[derive(Clone, Eq, PartialEq)]
pub struct Artist {
    /// `GID`.
    pub gid: i64,
    /// `ARTIST`.
    pub artist: String,
}

redacted_debug!(Artist);

/// Binds a download; `?1` is its `GID`.
fn download_values(download: &Download) -> (i64, i64, i64, i64, Option<&str>) {
    (
        download.gid,
        i64::from(download.state),
        i64::from(download.legacy),
        download.time,
        download.label.as_deref(),
    )
}

fn dirname_values(dirname: &Dirname) -> (i64, &str) {
    (dirname.gid, &dirname.dirname)
}

fn eh(
    writer: &mut Writer,
    body: impl FnOnce(&Connection) -> Result<(), Error>,
) -> Result<(), Error> {
    writer.write(Database::Eh, body)
}

/// Updates every download by `GID`: every row or none.
///
/// # Errors
///
/// [`Error::Constraint`] for a label that is not stored; nothing is written on
/// error.
pub fn update_downloads(writer: &mut Writer, downloads: &[Download]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            DOWNLOAD_UPDATE,
            downloads.iter().map(download_values),
        )
    })
}

/// Inserts a download or updates it when its `GID` exists.
///
/// # Errors
///
/// [`Error::Constraint`] for a missing gallery or an unknown label; nothing is
/// written on error.
pub fn upsert_download(writer: &mut Writer, download: &Download) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, DOWNLOAD_UPSERT, download_values(download))
    })
}

/// Upserts the gallery, then the download.
///
/// # Errors
///
/// A redacted [`Error`]; a failed download write keeps the gallery.
pub fn put_download_info(writer: &mut Writer, info: &DownloadInfo) -> Result<(), Error> {
    library::put_gallery(writer, &info.gallery)?;
    upsert_download(writer, &info.download)
}

/// [`put_download_info`], except that the favorite slot of a stored gallery row
/// stays.
///
/// # Errors
///
/// As [`put_download_info`].
pub fn put_download_info_keeping_favorite(
    writer: &mut Writer,
    info: &DownloadInfo,
) -> Result<(), Error> {
    library::put_gallery_keeping_favorite(writer, &info.gallery)?;
    upsert_download(writer, &info.download)
}

/// Deletes every download and then attempts to delete their galleries in one
/// batch, ignoring still-referenced galleries.
///
/// # Errors
///
/// A redacted [`Error`] from the download deletes only.
pub fn remove_download_infos(writer: &mut Writer, infos: &[DownloadInfo]) -> Result<(), Error> {
    if infos.is_empty() {
        return Ok(());
    }
    eh(writer, |connection| {
        room_writes::each(
            connection,
            DOWNLOAD_DELETE,
            infos.iter().map(|info| [info.download.gid]),
        )
    })?;
    try_delete_galleries(writer, infos.iter().map(|info| info.gallery.gid));
    Ok(())
}

/// Inserts artists, skipping existing pairs.
///
/// # Errors
///
/// [`Error::Constraint`] for an artist without its download (`OR IGNORE` does
/// not cover foreign keys); nothing is written on error.
pub fn insert_or_ignore_artists(writer: &mut Writer, artists: &[Artist]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            ARTIST_INSERT_OR_IGNORE,
            artists
                .iter()
                .map(|artist| (artist.gid, artist.artist.as_str())),
        )
    })
}

/// Deletes the artists of `gid`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn delete_artists_by_gid(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, ARTIST_DELETE_BY_GID, [gid])
    })
}

/// Unless `artists` is empty, deletes the artists of `gid`, then
/// inserts each artist with its own `GID`.
///
/// # Errors
///
/// A redacted [`Error`]; a failed insert keeps the delete.
pub fn put_download_artists(
    writer: &mut Writer,
    gid: i64,
    artists: &[Artist],
) -> Result<(), Error> {
    if artists.is_empty() {
        return Ok(());
    }
    delete_artists_by_gid(writer, gid)?;
    insert_or_ignore_artists(writer, artists)
}

/// For each row in order, upserts the download and, unless it has no artists,
/// replaces the stored ones, all in one transaction: a commit per row would
/// make a large backup import take minutes.
///
/// Stops at the first failure. Returns how many download rows are written,
/// with that failure; what was written before it stays. A failed commit writes
/// nothing.
pub(crate) fn merge_downloads(
    writer: &mut Writer,
    rows: &[(Download, Vec<Artist>)],
) -> (usize, Result<(), Error>) {
    let mut written = 0;
    let mut outcome = Ok(());
    let committed = eh(writer, |connection| {
        // The failure is kept aside: returning it would roll every row back.
        outcome = rows.iter().try_for_each(|(download, artists)| {
            room_writes::one(connection, DOWNLOAD_UPSERT, download_values(download))?;
            written += 1;
            if artists.is_empty() {
                return Ok(());
            }
            room_writes::one(connection, ARTIST_DELETE_BY_GID, [download.gid])?;
            room_writes::each(
                connection,
                ARTIST_INSERT_OR_IGNORE,
                artists
                    .iter()
                    .map(|artist| (artist.gid, artist.artist.as_str())),
            )
        });
        Ok(())
    });
    match committed {
        Ok(()) => (written, outcome),
        Err(error) => (0, Err(error)),
    }
}

/// Inserts a directory name or updates it.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn put_dirname(writer: &mut Writer, dirname: &Dirname) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, DIRNAME_UPSERT, dirname_values(dirname))
    })
}

/// Inserts directory names, skipping existing `GID`s.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn insert_or_ignore_dirnames(writer: &mut Writer, dirnames: &[Dirname]) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::each(
            connection,
            DIRNAME_INSERT_OR_IGNORE,
            dirnames.iter().map(dirname_values),
        )
    })
}

/// Deletes the directory name of `gid`.
///
/// # Errors
///
/// A redacted [`Error`]; nothing is written on error.
pub fn remove_dirname(writer: &mut Writer, gid: i64) -> Result<(), Error> {
    eh(writer, |connection| {
        room_writes::one(connection, DIRNAME_DELETE_BY_KEY, [gid])
    })
}
