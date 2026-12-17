//! The housekeeping of the files the application leaves behind.

use std::fs;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

use ehviewer_domain::storage_rules::plan;
use ehviewer_download::Location;

/// How many crash reports and saved pages stay.
pub const REPORTS_KEPT: i32 = 10;

/// The marker file that keeps media scanners out of a directory.
const NO_MEDIA: &str = ".nomedia";

/// Empties `directory`, creating it when it is missing.
///
/// # Errors
/// Any failure to create the directory or to delete an entry.
pub fn delete_content(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Deletes all but the `keep` most recently modified entries of `directory`,
/// creating it when it is missing. An entry that cannot be deleted stays; a
/// directory is deleted only while it is empty.
///
/// # Errors
/// Any failure to create or to list the directory.
pub fn trim_directory(directory: &Path, keep: i32) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let mut paths = Vec::new();
    let mut modified = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        modified.push(entry.metadata().ok().map_or(0, |metadata| {
            metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |elapsed| {
                    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
                })
        }));
        paths.push(entry.path());
    }
    for index in plan(&modified, keep) {
        let path = &paths[index];
        if fs::remove_file(path).is_err() {
            let _ = fs::remove_dir(path);
        }
    }
    Ok(())
}

/// Keeps the `.nomedia` marker of the download location in step with the media
/// scan setting: removed while media scanning is on, created while it is off.
/// A location whose root is not a directory is left alone.
///
/// # Errors
/// Any failure to look at or change the marker.
pub fn keep_no_media(location: &dyn Location, media_scan: bool) -> io::Result<()> {
    let Some(root) = location.root()? else {
        return Ok(());
    };
    if media_scan {
        root.delete(NO_MEDIA)
    } else if root.exists(NO_MEDIA)? {
        Ok(())
    } else {
        root.write_file(NO_MEDIA, b"")
    }
}

#[cfg(test)]
mod tests;
