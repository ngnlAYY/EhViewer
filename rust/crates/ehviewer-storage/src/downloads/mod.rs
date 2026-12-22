//! Download records.
//!
//! Rows map by column name. [`download_infos`] runs in one read transaction: the
//! downloads joined with their directory names and galleries, then every
//! `DOWNLOAD_ARTISTS` row in key order. Queries run only on the current
//! `EhDatabase` version; writes are in `writes`. Errors and `Debug` never carry
//! stored values.

use crate::{
    library::{self, Gallery},
    query::{self, Error, Store, redacted_debug},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use rusqlite::Row;
use std::collections::HashMap;

const DOWNLOAD_LIST: &str = "SELECT * FROM DOWNLOADS ORDER BY TIME";
const DOWNLOAD_JOIN_LIST: &str = "SELECT * FROM DOWNLOADS LEFT JOIN DOWNLOAD_DIRNAME USING(GID) LEFT JOIN GALLERIES USING(GID) ORDER BY TIME DESC";
const ARTIST_LIST: &str = "SELECT `GID`,`ARTIST` FROM `DOWNLOAD_ARTISTS` ORDER BY `GID`,`ARTIST`";
const DIRNAME_LOAD: &str = "SELECT * FROM DOWNLOAD_DIRNAME WHERE GID = ?";
const DIRNAME_LIST: &str = "SELECT * FROM DOWNLOAD_DIRNAME";

/// One `DOWNLOADS` row.
#[derive(Clone, Eq, PartialEq)]
pub struct Download {
    /// `GID`.
    pub gid: i64,
    /// `STATE`.
    pub state: i32,
    /// `LEGACY`.
    pub legacy: i32,
    /// `TIME` in epoch milliseconds.
    pub time: i64,
    /// `LABEL`.
    pub label: Option<String>,
}

/// One item of [`download_infos`].
#[derive(Clone, PartialEq)]
pub struct DownloadInfo {
    /// The `GALLERIES` row; a missing row is [`Error::Corrupt`].
    pub gallery: Gallery,
    /// `DIRNAME` from the `LEFT JOIN`.
    pub dirname: Option<String>,
    /// `DOWNLOAD_ARTISTS` values, in the relation query's row order.
    pub artists: Vec<String>,
    /// The `DOWNLOADS` row.
    pub download: Download,
}

/// One `DOWNLOAD_DIRNAME` row.
#[derive(Clone, Eq, PartialEq)]
pub struct Dirname {
    /// `GID`.
    pub gid: i64,
    /// `DIRNAME`.
    pub dirname: String,
}

redacted_debug!(Download, DownloadInfo, Dirname);

mod writes;
pub use writes::{
    Artist, delete_artists_by_gid, insert_or_ignore_artists, insert_or_ignore_dirnames,
    put_dirname, put_download_artists, put_download_info, put_download_info_keeping_favorite,
    remove_dirname, remove_download_infos, update_downloads, upsert_download,
};

fn download_row(row: &Row<'_>) -> Result<Download, Corrupt> {
    Ok(Download {
        gid: room_values::long(row, "GID")?,
        state: room_values::int(row, "STATE")?,
        legacy: room_values::int(row, "LEGACY")?,
        time: room_values::long(row, "TIME")?,
        label: room_values::nullable_text(row, "LABEL")?,
    })
}

fn dirname_row(row: &Row<'_>) -> Result<Dirname, Corrupt> {
    Ok(Dirname {
        gid: room_values::long(row, "GID")?,
        dirname: room_values::text(row, "DIRNAME")?,
    })
}

/// All `DOWNLOADS` rows, oldest first.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn downloads(store: &Store) -> Result<Vec<Download>, Error> {
    query::rows(store, Database::Eh, DOWNLOAD_LIST, [], download_row)
}

/// Downloads newest first, with gallery, directory name and artists.
///
/// # Errors
///
/// A redacted [`Error`]; a download whose gallery row is missing is
/// [`Error::Corrupt`]. No partial list is returned.
pub fn download_infos(store: &Store) -> Result<Vec<DownloadInfo>, Error> {
    let connection = query::current(store, Database::Eh)?;
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| Error::Unreadable)?;
    // A missing gallery leaves its `NOT NULL` columns `NULL`, which is corrupt.
    let mut infos = query::collect(&transaction, DOWNLOAD_JOIN_LIST, [], |row| {
        Ok(DownloadInfo {
            gallery: library::gallery_row(row)?,
            dirname: room_values::nullable_text(row, "DIRNAME")?,
            artists: Vec::new(),
            download: download_row(row)?,
        })
    })?;
    let artists = query::collect(&transaction, ARTIST_LIST, [], |row| {
        Ok((
            room_values::long(row, "GID")?,
            room_values::text(row, "ARTIST")?,
        ))
    })?;
    let positions: HashMap<i64, usize> = infos
        .iter()
        .enumerate()
        .map(|(position, info)| (info.download.gid, position))
        .collect();
    for (gid, artist) in artists {
        if let Some(&position) = positions.get(&gid) {
            infos[position].artists.push(artist);
        }
    }
    Ok(infos)
}

/// The directory name of one download.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn dirname(store: &Store, gid: i64) -> Result<Option<Dirname>, Error> {
    query::first(store, Database::Eh, DIRNAME_LOAD, [gid], dirname_row)
}

/// All directory names; there is no `ORDER BY`, so rows follow `SQLite`'s scan.
///
/// # Errors
///
/// A redacted [`Error`]; no partial list is returned.
pub fn dirnames(store: &Store) -> Result<Vec<Dirname>, Error> {
    query::rows(store, Database::Eh, DIRNAME_LIST, [], dirname_row)
}
