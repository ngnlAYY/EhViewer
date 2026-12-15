//! The path a document of a granted tree is shown as.

use std::path::{Path, PathBuf};

use url::Url;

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

/// The authority and the document identifier of a document URI
/// (`content://<authority>/tree/<tree>/document/<document>`, or
/// `content://<authority>/document/<document>`), percent-decoded; the
/// identifier is the last one the URI names.
#[must_use]
pub fn document_of(uri: &str) -> Option<(String, String)> {
    let uri = Url::parse(uri).ok()?;
    let authority = uri.host_str()?.to_owned();
    let mut segments = uri.path_segments()?;
    let mut document = None;
    while let Some(segment) = segments.next() {
        if matches!(segment, "tree" | "document") {
            document = segments.next().map(decode);
        }
    }
    Some((authority, document?))
}

/// The percent-decoded text of `segment`; an invalid escape stays as it is.
fn decode(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        if let Some(byte) = escaped {
            decoded.push(byte);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// The text a location is shown as: the path of a `file` URI, the file
/// system path of a document URI ([`display_path`]), and otherwise the URI
/// itself.
#[must_use]
pub fn shown(uri: &str, external_storage: &Path, cache_dirs: &[PathBuf]) -> String {
    if let Some(path) = uri.strip_prefix("file://") {
        return path.to_owned();
    }
    document_of(uri)
        .and_then(|(authority, id)| display_path(&authority, &id, external_storage, cache_dirs))
        .unwrap_or_else(|| uri.to_owned())
}

#[cfg(test)]
mod tests;
