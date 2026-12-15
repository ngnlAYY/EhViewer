//! The path a document of a granted tree is shown as.

use std::path::{Path, PathBuf};

/// The authority of the document provider of shared storage volumes.
const EXTERNAL_STORAGE_AUTHORITY: &str = "com.android.externalstorage.documents";

/// The file system path a document is shown as, from its identifier
/// (`<volume>:<path>`): below the primary volume's directory
/// `external_storage` for the primary volume of the external storage provider,
/// and otherwise below the volume's directory found inside one of the
/// application's external cache directories, `cache_dirs`.
///
/// `None` when the identifier names no volume or the volume is nowhere to be
/// found; the caller shows the URI then.
#[must_use]
pub fn display_path(
    authority: &str,
    document_id: &str,
    external_storage: &Path,
    cache_dirs: &[PathBuf],
) -> Option<String> {
    let (volume, path) = document_id.split_once(':')?;
    if authority == EXTERNAL_STORAGE_AUTHORITY && volume == "primary" {
        return Some(format!("{}/{path}", external_storage.to_string_lossy()));
    }
    cache_dirs.iter().find_map(|directory| {
        let directory = directory.to_string_lossy();
        let index = directory.find(volume)?;
        Some(format!("{}/{path}", &directory[..index + volume.len()]))
    })
}

#[cfg(test)]
mod tests;
