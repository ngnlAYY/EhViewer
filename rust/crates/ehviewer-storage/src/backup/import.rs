//! Merging a backup copy of the library database into the current one.
//!
//! Import copies the chosen file to a scratch path beside the live database
//! and opens it like the live one, so older schema versions migrate and an
//! empty file gets the schema. It then merges table by table. Every step is its
//! own transaction; when one fails, the earlier ones stay. A new download
//! takes the backup's page count, also into a gallery row already stored; one
//! whose stored gallery cannot be read or counted is left out, and the import
//! reports that failure after the other steps. A copy carrying views, triggers
//! other than Room's FTS sync triggers, other virtual tables or generated
//! columns is refused before it is opened: its statements need not end. Labels
//! and downloads are planned with [`ehviewer_domain::backup_import`], which
//! also names the current downloads that take the label and time of the backup.

use crate::{
    downloads::{self, Artist, Download, DownloadInfo},
    inspection,
    library::{self, Gallery},
    lists::{self, DownloadLabel, QuickSearch},
    query::{self, Error, redacted_debug},
    writer::{self, OpenError, Platform, Writer},
};
use ehviewer_database::schema::Database;
use ehviewer_domain::{
    backup_import::{self, ExistingDownload, ImportDownload, ImportLabel, ImportSnapshot, Merge},
    library::quick_search_import_positions,
};
use rusqlite::{Connection, OpenFlags};
use std::{
    collections::{HashMap, HashSet},
    fmt, fs, io,
    path::Path,
};

/// A row per schema object that `EhDatabase` never holds and that would run
/// statements of the file's choosing while the copy is opened and read.
const UNEXPECTED_OBJECTS: &str = "
    SELECT 1 FROM sqlite_master WHERE type = 'view'
        OR (type = 'trigger'
            AND NOT (name GLOB 'room_fts_content_sync_*' AND name NOT GLOB '*[^A-Za-z0-9_]*'
                AND tbl_name = 'GALLERIES'))
        OR (type = 'table' AND coalesce(rootpage, 0) = 0
            AND name NOT IN ('GALLERIES_FTS', 'GalleryFts'))
    UNION ALL
    SELECT 1 FROM sqlite_master AS m, pragma_table_xinfo(m.name) AS c
        WHERE m.type = 'table' AND m.rootpage > 0 AND c.hidden <> 0";

/// What an import changed in the downloads and labels of the current database.
#[derive(Clone, Default, PartialEq)]
pub struct Imported {
    /// Every label inserted, with its new `_id`, in order.
    pub labels: Vec<DownloadLabel>,
    /// Every download whose `DOWNLOADS` row was written, with its planned state,
    /// in order.
    pub downloads: Vec<DownloadInfo>,
    /// Every current download that took the backup's label and time, in order.
    pub restored: Vec<Restored>,
}

/// A current download that took the label and time of its backup row.
#[derive(Clone, PartialEq)]
pub struct Restored {
    /// The `DOWNLOADS` row as written.
    pub download: Download,
    /// The backup's artists, which replace the stored ones unless there are
    /// none.
    pub artists: Vec<String>,
}

redacted_debug!(Imported, Restored);

/// Redacted import failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportError {
    /// The scratch path names the current database file; nothing was done.
    ScratchIsCurrent,
    /// Reading the source or writing the scratch copy failed.
    Copy,
    /// The scratch copy could not be opened as the library database.
    Open(OpenError),
    /// The current store is not the library database, or a read or write during
    /// the merge failed.
    Store(Error),
    /// The new label positions would not fit in 32 bits.
    Plan,
    /// A scratch file could not be deleted: a journal beside it before the
    /// copy, or the copy itself after a complete merge.
    Cleanup,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ScratchIsCurrent => f.write_str("scratch copy path is the current database"),
            Self::Copy => f.write_str("backup could not be copied for import"),
            Self::Open(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
            Self::Plan => f.write_str("backup label positions exceed the 32-bit range"),
            Self::Cleanup => f.write_str("scratch copy could not be deleted"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<Error> for ImportError {
    fn from(error: Error) -> Self {
        Self::Store(error)
    }
}

/// Copies `source` to `scratch`, opens it as the library database with
/// `platform`, merges it into `writer`, then closes and deletes the copy.
///
/// The merge order is: galleries and progress (insert or ignore), new labels
/// appended after the current ones, directory names (insert or ignore),
/// downloads oldest first (the download row, then its artists; the new ones,
/// then the current ones that are restored), history
/// (insert or ignore), quick searches with new names appended, local favorites
/// (insert or ignore) and filters.
///
/// Returns the labels and downloads added and the downloads restored, also on
/// failure, together with the outcome.
///
/// # Errors
///
/// [`ImportError::ScratchIsCurrent`] and a `writer` on another database fail
/// before anything is copied. Later failures are the first one met; a failed
/// delete of the copy is reported only when everything else succeeded.
pub fn import(
    writer: &mut Writer,
    source: &mut impl io::Read,
    scratch: &Path,
    platform: &Platform,
) -> (Imported, Result<(), ImportError>) {
    let mut imported = Imported::default();
    let outcome = start(writer, scratch).and_then(|()| {
        remove_sidecars(scratch)?;
        copy(source, scratch).map_err(|_| {
            // The partial copy would hold space until the next import.
            let _ = fs::remove_file(scratch);
            ImportError::Copy
        })?;
        let merged = refuse_unexpected_objects(scratch)
            .and_then(|()| writer::open(scratch, Database::Eh, platform).map_err(ImportError::Open))
            .and_then(|old| merge(writer, &old, &mut imported));
        merged.and(removed(fs::remove_file(scratch)))
    });
    (imported, outcome)
}

/// Refuses a store that is not the library database and a scratch path
/// that resolves to the current database file.
fn start(writer: &Writer, scratch: &Path) -> Result<(), ImportError> {
    let current = query::current(writer, Database::Eh)?
        .path()
        .map(fs::canonicalize);
    match (current, fs::canonicalize(scratch)) {
        (Some(Ok(current)), Ok(scratch)) if current == scratch => {
            Err(ImportError::ScratchIsCurrent)
        }
        _ => Ok(()),
    }
}

/// Deletes the journal files beside `scratch`. A process that dies during an
/// import leaves them, and `SQLite` would replay them over the next copy.
fn remove_sidecars(scratch: &Path) -> Result<(), ImportError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut path = scratch.as_os_str().to_owned();
        path.push(suffix);
        removed(fs::remove_file(path))?;
    }
    Ok(())
}

/// Refuses a copy holding any of [`UNEXPECTED_OBJECTS`], or one whose schema
/// cannot be read. Only reads the copy; an empty file passes.
fn refuse_unexpected_objects(scratch: &Path) -> Result<(), ImportError> {
    let found = Connection::open_with_flags(scratch, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .and_then(|copy| copy.prepare(UNEXPECTED_OBJECTS)?.exists([]));
    match found {
        Ok(false) => Ok(()),
        _ => Err(ImportError::Open(OpenError::Inspection(
            inspection::Error::Unreadable,
        ))),
    }
}

fn copy(source: &mut impl io::Read, scratch: &Path) -> io::Result<u64> {
    io::copy(source, &mut fs::File::create(scratch)?)
}

/// Maps a delete of a scratch file; a missing file is not an error.
pub(super) fn removed(result: io::Result<()>) -> Result<(), ImportError> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(ImportError::Cleanup),
        _ => Ok(()),
    }
}

fn merge(writer: &mut Writer, old: &Writer, imported: &mut Imported) -> Result<(), ImportError> {
    library::insert_or_ignore_galleries(writer, &library::galleries(old)?)?;
    library::insert_or_ignore_progress(writer, &library::progress(old)?)?;

    let labels = lists::download_labels(old)?;
    for label in plan_labels(&lists::download_labels(writer)?, &labels)? {
        imported
            .labels
            .push(lists::add_download_label(writer, &label)?);
    }

    downloads::insert_or_ignore_dirnames(writer, &downloads::dirnames(old)?)?;

    let mut infos = downloads::download_infos(old)?;
    infos.reverse();
    let mut rows = Vec::new();
    let mut shown = Vec::new();
    let mut read = Ok(());
    // Read before the backup's history joins it.
    let visited: HashSet<i64> = library::history(writer)?
        .iter()
        .map(|record| record.gid)
        .collect();
    let (added, restored) = plan_downloads(&downloads::downloads(writer)?, &visited, &infos)?;
    for mut info in added {
        // The first step stored the gallery or kept the current one, which is
        // the one the download shows.
        match downloaded_gallery(writer, &info.gallery) {
            Ok(Some(stored)) => info.gallery = stored,
            Ok(None) => {}
            Err(error) => {
                // The download is left out: the download list reads the
                // gallery of every row and would not load with an unreadable
                // one, and one not counted would show another count than its
                // files hold.
                read = read.and(Err(error));
                continue;
            }
        }
        rows.push((
            info.download.clone(),
            artist_rows(info.download.gid, &info.artists),
        ));
        // A directory name the database held before the import is the one kept.
        info.dirname = downloads::dirname(writer, info.download.gid)?.map(|row| row.dirname);
        shown.push(info);
    }
    rows.extend(restored.iter().map(|restored| {
        let artists = artist_rows(restored.download.gid, &restored.artists);
        (restored.download.clone(), artists)
    }));
    let (written, outcome) = downloads::merge_downloads(writer, &rows);
    let restored_written = written.saturating_sub(shown.len());
    imported.downloads.extend(shown.into_iter().take(written));
    imported
        .restored
        .extend(restored.into_iter().take(restored_written));
    outcome?;

    library::insert_or_ignore_history(writer, &library::history(old)?)?;

    let searches = lists::quick_searches(old)?;
    let current = lists::quick_searches(writer)?;
    lists::insert_quick_searches(writer, &plan_quick_searches(&current, searches))?;

    library::insert_or_ignore_local_favorites(writer, &library::local_favorites(old)?)?;

    for filter in lists::filters(old)? {
        lists::add_filter(writer, &filter)?;
    }
    Ok(read?)
}

/// The stored gallery of a new download, first given the page count of
/// `backup` where that states one: it is what the download holds, while a row
/// kept by history or a local favorite counts what the site last said.
fn downloaded_gallery(writer: &mut Writer, backup: &Gallery) -> Result<Option<Gallery>, Error> {
    let Some(mut stored) = library::gallery(writer, backup.gid)? else {
        return Ok(None);
    };
    if backup.pages > 0 && backup.pages != stored.pages {
        stored.pages = backup.pages;
        library::put_gallery_keeping_favorite(writer, &stored)?;
    }
    Ok(Some(stored))
}

fn import_label(label: &DownloadLabel) -> ImportLabel {
    ImportLabel {
        label: label.label.clone(),
        position: label.position,
    }
}

fn planned(request: &ImportSnapshot) -> Result<Merge, ImportError> {
    backup_import::merge(request).map_err(|_| ImportError::Plan)
}

/// New names only, appended after the current positions, each without its
/// source `_id`.
fn plan_labels(
    current: &[DownloadLabel],
    imported: &[DownloadLabel],
) -> Result<Vec<DownloadLabel>, ImportError> {
    let plan = planned(&ImportSnapshot {
        existing: Vec::new(),
        downloads: Vec::new(),
        current_labels: current.iter().map(import_label).collect(),
        labels: imported.iter().map(import_label).collect(),
    })?;
    Ok(plan
        .labels
        .iter()
        .map(|row| DownloadLabel {
            position: row.position,
            id: None,
            ..imported[row.source_index].clone()
        })
        .collect())
}

fn artist_rows(gid: i64, artists: &[String]) -> Vec<Artist> {
    artists
        .iter()
        .map(|artist| Artist {
            gid,
            artist: artist.clone(),
        })
        .collect()
}

/// The first download of every gid not already present, waiting and
/// downloading states reset to none, and the current downloads that take the
/// label and time of their backup row.
fn plan_downloads(
    existing: &[Download],
    visited: &HashSet<i64>,
    imported: &[DownloadInfo],
) -> Result<(Vec<DownloadInfo>, Vec<Restored>), ImportError> {
    let plan = planned(&ImportSnapshot {
        existing: existing
            .iter()
            .map(|download| ExistingDownload {
                gid: download.gid,
                time: download.time,
                labelled: download.label.is_some(),
                visited: visited.contains(&download.gid),
            })
            .collect(),
        downloads: imported
            .iter()
            .map(|info| ImportDownload {
                gid: info.gallery.gid,
                state: info.download.state,
                time: info.download.time,
            })
            .collect(),
        current_labels: Vec::new(),
        labels: Vec::new(),
    })?;
    let added = plan
        .downloads
        .iter()
        .map(|row| {
            let mut info = imported[row.source_index].clone();
            info.download.state = row.state;
            info
        })
        .collect();
    let current: HashMap<i64, &Download> = existing
        .iter()
        .map(|download| (download.gid, download))
        .collect();
    let restored = plan
        .restored
        .iter()
        .map(|row| {
            let source = &imported[row.source_index];
            Restored {
                download: Download {
                    label: source.download.label.clone(),
                    time: source.download.time,
                    ..current[&row.gid].clone()
                },
                artists: source.artists.clone(),
            }
        })
        .collect();
    Ok((added, restored))
}

/// Names not already present, appended after the current rows, each without
/// its source `_id`.
fn plan_quick_searches(current: &[QuickSearch], imported: Vec<QuickSearch>) -> Vec<QuickSearch> {
    let names = |searches: &[QuickSearch]| -> Vec<String> {
        searches.iter().map(|search| search.name.clone()).collect()
    };
    let positions = quick_search_import_positions(
        &names(current),
        &names(&imported),
        i32::try_from(current.len()).unwrap_or(i32::MAX),
    );
    imported
        .into_iter()
        .zip(positions)
        .filter_map(|(search, position)| {
            position.map(|position| QuickSearch {
                id: None,
                position,
                ..search
            })
        })
        .collect()
}
