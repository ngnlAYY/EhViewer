//! Documents addressed by opaque identifiers, and the rules that make a
//! document tree a flat directory of named files.
//!
//! A [`DocumentStore`] is the platform: the Storage Access Framework on
//! Android. [`DocumentDirectory`] implements the spider's directory over any
//! store, and [`DocumentLocation`] the download manager's location.
//! [`encode_uri_segment`] spells a document identifier inside a document
//! address. Plain paths are not documents: they are read through the file
//! system (`ehviewer_download::HostLocation`).

mod directory;
mod location;
mod mime;
mod uri;

#[cfg(test)]
pub(crate) mod memory;

use std::fs::File;
use std::io::{self, Write};

use ehviewer_spider::storage::ReadSeek;

pub use directory::DocumentDirectory;
pub use location::DocumentLocation;
pub use mime::mime_type;
pub use uri::encode_uri_segment;

/// What a document is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// A file with content.
    File,
    /// A directory of documents.
    Directory,
}

/// One child of a directory document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// The display name.
    pub name: String,
    /// The identifier of the document in its store.
    pub id: String,
    /// Whether the document is a file or a directory.
    pub kind: Kind,
}

/// The documents of one platform store.
///
/// Identifiers are opaque to callers; a store accepts the ones it returned and
/// the root it was opened on. Every call may block on the platform.
pub trait DocumentStore: Send + Sync {
    /// The children of a directory document.
    ///
    /// # Errors
    /// Any failure to list, including a revoked permission.
    fn children(&self, directory: &str) -> io::Result<Vec<Entry>>;

    /// Whether the document exists and is a directory; a missing or
    /// unreadable document is `false`.
    fn is_directory(&self, document: &str) -> bool;

    /// The name the store shows the document by; `None` when it tells none.
    ///
    /// # Errors
    /// Any failure to ask, including a document that is gone.
    fn display_name(&self, document: &str) -> io::Result<Option<String>>;

    /// Creates a file with the given MIME type in a directory and returns its
    /// identifier.
    ///
    /// # Errors
    /// Any failure to create.
    fn create_file(&self, directory: &str, name: &str, mime: &str) -> io::Result<String>;

    /// Creates a directory in a directory and returns its identifier.
    ///
    /// # Errors
    /// Any failure to create.
    fn create_directory(&self, directory: &str, name: &str) -> io::Result<String>;

    /// Renames a document and returns its identifier, which may change.
    ///
    /// # Errors
    /// Any failure to rename.
    fn rename(&self, document: &str, name: &str) -> io::Result<String>;

    /// Deletes a document and, for a directory, everything in it.
    ///
    /// # Errors
    /// Any failure to delete.
    fn delete(&self, document: &str) -> io::Result<()>;

    /// Opens a file for reading with random access.
    ///
    /// # Errors
    /// Any failure to open.
    fn reader(&self, document: &str) -> io::Result<Box<dyn ReadSeek>>;

    /// The document as a seekable file, when the store can open one; `None`
    /// when it offers only a stream.
    ///
    /// # Errors
    /// Any failure to open.
    fn file(&self, _document: &str) -> io::Result<Option<File>> {
        Ok(None)
    }

    /// Opens a file for writing; the content is replaced.
    ///
    /// # Errors
    /// Any failure to open.
    fn writer(&self, document: &str) -> io::Result<Box<dyn Write + Send>>;
}

/// A file name is one component: not empty, not `.` or `..`, no separator.
pub(crate) fn check_name(name: &str) -> io::Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a file name is one path component",
        ));
    }
    Ok(())
}
