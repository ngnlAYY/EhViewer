//! Download records.
//!
//! Rows map by column name. [`download_infos`] runs in one read transaction: the
//! main query, then the `GALLERIES` and `DOWNLOAD_ARTISTS` rows of the listed
//! gids in batches of 999 ascending keys. Queries run only on the current
//! `EhDatabase` version; writes are in `writes`. Errors and `Debug` never carry
//! stored values.

use crate::{
    library::{self, Gallery},
    query::{self, Error, Store, redacted_debug},
    room_values::{self, Corrupt},
};
use ehviewer_database::schema::Database;
use rusqlite::{Connection, Row, params_from_iter};
use std::collections::{BTreeSet, HashMap, HashSet};

const DOWNLOAD_LIST: &str = "SELECT * FROM DOWNLOADS ORDER BY TIME";
const DOWNLOAD_JOIN_LIST: &str =
    "SELECT * FROM DOWNLOADS LEFT JOIN DOWNLOAD_DIRNAME USING(GID) ORDER BY TIME DESC";
const GALLERY_RELATION: &str = "SELECT `GID`,`TOKEN`,`TITLE`,`TITLE_JPN`,`THUMB`,`CATEGORY`,`POSTED`,`UPLOADER`,`RATING`,`SIMPLE_TAGS`,`PAGES`,`SIMPLE_LANGUAGE`,`FAVORITE_SLOT` FROM `GALLERIES` WHERE `GID` IN (";
const ARTIST_RELATION: &str = "SELECT `GID`,`ARTIST` FROM `DOWNLOAD_ARTISTS` WHERE `GID` IN (";
const COUNT_BY_LABEL: &str = "SELECT LABEL, COUNT(*) AS COUNT FROM DOWNLOADS LEFT JOIN DOWNLOAD_LABELS USING(LABEL) GROUP BY LABEL";
const COUNT_BY_ARTIST: &str = "SELECT ARTIST, COUNT(*) AS COUNT FROM DOWNLOADS LEFT JOIN DOWNLOAD_ARTISTS USING(GID) GROUP BY ARTIST ORDER BY COUNT DESC, ARTIST";
const DIRNAME_LOAD: &str = "SELECT * FROM DOWNLOAD_DIRNAME WHERE GID = ?";
const DIRNAME_LIST: &str = "SELECT * FROM DOWNLOAD_DIRNAME";

/// Number of keys per relation query (keys in ascending order).
const RELATION_BATCH: usize = 999;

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

/// One group of a count query, in result order.
#[derive(Clone, Eq, PartialEq)]
pub struct GroupCount {
    /// The `LABEL` or `ARTIST` group; `None` for the `NULL` group.
    pub key: Option<String>,
    /// `COUNT`.
    pub count: i32,
}

redacted_debug!(Download, DownloadInfo, Dirname, GroupCount);

mod writes;
pub use writes::{
    Artist, delete_artists_by_gid, delete_download, delete_downloads, insert_downloads,
    insert_or_ignore_artists, insert_or_ignore_dirnames, put_dirname, put_download_artists,
    put_download_info, remove_dirname, remove_download_info, remove_download_infos,
    update_downloads, upsert_download,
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

/// The relation query for one batch of keys.
fn relation_sql(prefix: &str, keys: &[i64]) -> String {
    let mut sql = String::from(prefix);
    for index in 0..keys.len() {
        if index > 0 {
            sql.push(',');
        }
        sql.push('?');
    }
    sql.push(')');
    sql
}

/// Relation rows keyed by `GID`.
struct Relations {
    galleries: HashMap<i64, Gallery>,
    artists: HashMap<i64, Vec<String>>,
}

fn relations(connection: &Connection, keys: &[i64]) -> Result<Relations, Error> {
    let mut galleries = HashMap::new();
    for batch in keys.chunks(RELATION_BATCH) {
        let sql = relation_sql(GALLERY_RELATION, batch);
        for gallery in query::collect(
            connection,
            &sql,
            params_from_iter(batch),
            library::gallery_row,
        )? {
            galleries.insert(gallery.gid, gallery);
        }
    }
    let mut artists: HashMap<i64, Vec<String>> =
        keys.iter().map(|&gid| (gid, Vec::new())).collect();
    for batch in keys.chunks(RELATION_BATCH) {
        let sql = relation_sql(ARTIST_RELATION, batch);
        let rows = query::collect(connection, &sql, params_from_iter(batch), |row| {
            Ok((
                room_values::long(row, "GID")?,
                room_values::text(row, "ARTIST")?,
            ))
        })?;
        for (gid, artist) in rows {
            if let Some(list) = artists.get_mut(&gid) {
                list.push(artist);
            }
        }
    }
    Ok(Relations { galleries, artists })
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
    let rows = query::collect(&transaction, DOWNLOAD_JOIN_LIST, [], |row| {
        Ok((
            download_row(row)?,
            room_values::nullable_text(row, "DIRNAME")?,
        ))
    })?;
    let keys: Vec<i64> = rows
        .iter()
        .map(|(download, _)| download.gid)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let Relations { galleries, artists } = relations(&transaction, &keys)?;
    rows.into_iter()
        .map(|(download, dirname)| {
            Ok(DownloadInfo {
                gallery: galleries
                    .get(&download.gid)
                    .cloned()
                    .ok_or(Error::Corrupt)?,
                dirname,
                artists: artists.get(&download.gid).cloned().unwrap_or_default(),
                download,
            })
        })
        .collect()
}

fn group_counts(store: &Store, sql: &str, key: &str) -> Result<Vec<GroupCount>, Error> {
    let rows = query::rows(store, Database::Eh, sql, [], |row| {
        Ok(GroupCount {
            key: room_values::nullable_text(row, key)?,
            count: room_values::int(row, "COUNT")?,
        })
    })?;
    // The first row of a key wins and keeps its position.
    let mut seen = HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|entry| seen.insert(entry.key.clone()))
        .collect())
}

/// Download counts per label, in `GROUP BY` order; the `NULL` label is `None`.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn count_by_label(store: &Store) -> Result<Vec<GroupCount>, Error> {
    group_counts(store, COUNT_BY_LABEL, "LABEL")
}

/// Download counts per artist: most downloads first.
///
/// # Errors
///
/// A redacted [`Error`].
pub fn count_by_artist(store: &Store) -> Result<Vec<GroupCount>, Error> {
    group_counts(store, COUNT_BY_ARTIST, "ARTIST")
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
