//! The fingerprint of a shared image.

use std::io;

use ehviewer_net::gallery::image_hash::sha1_hex;
use url::Url;

use crate::documents::DocumentStore;

/// The lowercase hexadecimal SHA-1 of the image `stream` names, which the
/// site searches by.
///
/// A `file` URI is read from `files` by its path, any other URI from
/// `content` by its text.
///
/// # Errors
/// Any failure to open or read the image.
pub fn image_hash(
    files: &dyn DocumentStore,
    content: &dyn DocumentStore,
    stream: &str,
) -> io::Result<String> {
    let path = Url::parse(stream)
        .ok()
        .filter(|url| url.scheme() == "file")
        .and_then(|url| url.to_file_path().ok());
    let reader = match path {
        Some(path) => files.reader(&path.to_string_lossy())?,
        None => content.reader(stream)?,
    };
    sha1_hex(reader)
}
