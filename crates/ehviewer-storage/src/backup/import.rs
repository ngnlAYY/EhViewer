//! `EhDB.importDB`: merge a backup copy of `EhDatabase` into the current one.
//!
//! The original copies the chosen file to `tmp.db` beside the live database
//! (`file sendTo dbFile`) and opens it with Room like the live one
//! (`Schema17to18` registered), so older versions migrate and an empty file is
//! created. It then merges DAO call by DAO call. Every call is its own
//! transaction; when one fails, the earlier ones stay. The copy is closed and
//! its main file deleted afterwards, also after a failure, but not when the copy
//! itself failed. `DownloadManager` plans labels and downloads with the Rust
//! backup planner (`ehviewer_domain::backup_import`) against its in-memory lists,
//! which mirror the `DOWNLOAD_LABELS` and `DOWNLOADS` rows read here. The same
//! planners run here unchanged, without the JNI transport's byte limits.

use crate::{
    downloads::{self, Artist, Download, DownloadInfo},
    library,
    lists::{self, DownloadLabel, QuickSearch},
    query::{self, Error, redacted_debug},
    writer::{self, OpenError, Platform, Writer},
};
use ehviewer_database::schema::Database;
use ehviewer_domain::{
    backup_import::{self, BackupImportPlan, BackupImportRequest, ImportDownload, ImportLabel},
    library::{LIBRARY_RULE_API_VERSION, QuickSearchImportRequest, plan_quick_search_import},
};
use std::{fmt, fs, io, path::Path};

/// What the original's `DownloadManager` appends to its in-memory lists.
#[derive(Clone, Default, PartialEq)]
pub struct Imported {
    /// `addDownloadLabel`: every label inserted, with its new `_id`, in order.
    pub labels: Vec<DownloadLabel>,
    /// `addDownload`: every download whose `DOWNLOADS` row was written, with
    /// its planned state, in order.
    pub downloads: Vec<DownloadInfo>,
}

redacted_debug!(Imported);

/// Redacted import failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportError {
    /// The scratch path names the current database file; nothing was done.
    ScratchIsCurrent,
    /// Reading the source or writing the scratch copy failed.
    Copy,
    /// Room could not open the scratch copy as `EhDatabase`.
    Open(OpenError),
    /// The current store is not `EhDatabase`, a read of the copy failed, or a
    /// write of the current database failed.
    Store(Error),
    /// The backup planner refused the labels or downloads, where the original
    /// throws `RustFailureException`.
    Plan,
    /// Everything was merged, but the scratch copy could not be deleted.
    Cleanup,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ScratchIsCurrent => f.write_str("scratch copy path is the current database"),
            Self::Copy => f.write_str("backup could not be copied for import"),
            Self::Open(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
            Self::Plan => f.write_str("backup labels or downloads exceed the import planner"),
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

/// `EhDB.importDB`: copy `source` to `scratch`, open it as `EhDatabase` with
/// `platform`, merge it into `writer`, then close and delete the copy.
///
/// The merge order is the original's: galleries and progress (`insertOrIgnore`),
/// new labels (`DownloadManager.addDownloadLabel`), directory names
/// (`insertOrIgnore`), downloads oldest first (`DownloadManager.addDownload`:
/// `putDownloadInfo`, then `putDownloadArtist`), history (`insertOrIgnore`),
/// quick searches with new names appended (`resolveQuickSearchImport`), local
/// favorites (`insertOrIgnore`) and filters (`addFilter`).
///
/// Returns what was added to the in-memory download lists so far, together
/// with the outcome; earlier steps stay written when a later one fails.
///
/// # Errors
///
/// [`ImportError::ScratchIsCurrent`] and a non-`EhDatabase` `writer` fail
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
        copy(source, scratch).map_err(|_| ImportError::Copy)?;
        let merged = writer::open(scratch, Database::Eh, platform)
            .map_err(ImportError::Open)
            .and_then(|old| merge(writer, &old, &mut imported));
        merged.and(removed(fs::remove_file(scratch)))
    });
    (imported, outcome)
}

/// Refuses a store that is not the current `EhDatabase` and a scratch path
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

/// `file sendTo dbFile`: create or truncate, then copy every byte.
fn copy(source: &mut impl io::Read, scratch: &Path) -> io::Result<u64> {
    io::copy(source, &mut fs::File::create(scratch)?)
}

/// `dbFile.delete()` (`deleteRecursively`, no error for a missing file).
pub(super) fn removed(result: io::Result<()>) -> Result<(), ImportError> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(ImportError::Cleanup),
        _ => Ok(()),
    }
}

/// The body of `importDB` between opening and releasing the copy.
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
    for info in plan_downloads(&downloads::downloads(writer)?, &infos)? {
        downloads::put_download_info(writer, &info)?;
        let artists: Vec<Artist> = info
            .artists
            .iter()
            .map(|artist| Artist {
                gid: info.download.gid,
                artist: artist.clone(),
            })
            .collect();
        let gid = info.gallery.gid;
        imported.downloads.push(info);
        downloads::put_download_artists(writer, gid, &artists)?;
    }

    library::insert_or_ignore_history(writer, &library::history(old)?)?;

    let searches = lists::quick_searches(old)?;
    let current = lists::quick_searches(writer)?;
    lists::insert_quick_searches(writer, &plan_quick_searches(&current, searches))?;

    library::insert_or_ignore_local_favorites(writer, &library::local_favorites(old)?)?;

    for filter in lists::filters(old)? {
        lists::add_filter(writer, &filter)?;
    }
    Ok(())
}

/// A Java `String`'s code units as UTF-16LE bytes (`importLabel`).
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn import_label(label: &DownloadLabel) -> ImportLabel {
    ImportLabel {
        label_utf16: utf16(&label.label).into(),
        position: label.position,
    }
}

fn planned(request: &BackupImportRequest) -> Result<BackupImportPlan, ImportError> {
    backup_import::build_envelope(request)
        .payload
        .ok_or(ImportError::Plan)
}

/// `planDownloadLabelImport`: new names only, appended after the current
/// positions, each without its old `_id`.
fn plan_labels(
    current: &[DownloadLabel],
    imported: &[DownloadLabel],
) -> Result<Vec<DownloadLabel>, ImportError> {
    let plan = planned(&BackupImportRequest {
        version: 1,
        existing_gids: Vec::new(),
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

/// `planDownloadImport`: the first download of every gid not already present,
/// waiting and downloading states reset to none.
fn plan_downloads(
    existing: &[Download],
    imported: &[DownloadInfo],
) -> Result<Vec<DownloadInfo>, ImportError> {
    let plan = planned(&BackupImportRequest {
        version: 1,
        existing_gids: existing.iter().map(|download| download.gid).collect(),
        downloads: imported
            .iter()
            .map(|info| ImportDownload {
                gid: info.gallery.gid,
                state: info.download.state,
            })
            .collect(),
        current_labels: Vec::new(),
        labels: Vec::new(),
    })?;
    Ok(plan
        .downloads
        .iter()
        .map(|row| {
            let mut info = imported[row.source_index].clone();
            info.download.state = row.state;
            info
        })
        .collect())
}

/// `resolveQuickSearchImport`: names not already present, appended after the
/// current rows, each without its old `_id`.
fn plan_quick_searches(current: &[QuickSearch], imported: Vec<QuickSearch>) -> Vec<QuickSearch> {
    let names =
        |searches: &[QuickSearch]| searches.iter().map(|search| search.name.clone()).collect();
    let plan = plan_quick_search_import(&QuickSearchImportRequest {
        version: LIBRARY_RULE_API_VERSION,
        current_names: names(current),
        imported_names: names(&imported),
        current_count: i32::try_from(current.len()).unwrap_or(i32::MAX),
    });
    imported
        .into_iter()
        .zip(plan.positions)
        .filter_map(|(search, position)| {
            position.map(|position| QuickSearch {
                id: None,
                position,
                ..search
            })
        })
        .collect()
}
