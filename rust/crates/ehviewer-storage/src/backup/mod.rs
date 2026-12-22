//! Export of the library database and import of a backup copy.
//!
//! [`export`] has `SQLite` write a compact copy of one snapshot of the
//! database into a file beside it (`VACUUM INTO`), which holds everything
//! committed by then whatever other connections do, streams that file to the
//! caller's sink and deletes it; choosing and opening the destination stays with
//! the caller. The export needs free space for the copy. [`import`] merges a
//! backup copy into the current database.

use crate::{
    query::{self, Error},
    writer::Writer,
};
use ehviewer_database::schema::Database;
use std::{
    fmt,
    fs::{self, File},
    io,
};

mod import;
pub use import::{ImportError, Imported, import};

#[cfg(test)]
mod tests;

/// Redacted export failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportError {
    /// The store is not the current `EhDatabase`, or `SQLite` could not write
    /// the copy; nothing reached the sink.
    Store(Error),
    /// Reading the copy or writing the sink failed; the sink may hold a partial
    /// copy.
    Copy,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => error.fmt(f),
            Self::Copy => f.write_str("database copy could not be exported"),
        }
    }
}

impl std::error::Error for ExportError {}

/// Writes a copy of the database into `sink`. Returns the number of bytes
/// copied.
///
/// # Errors
///
/// [`ExportError::Store`] before anything is copied, [`ExportError::Copy`] while
/// copying.
pub fn export(writer: &mut Writer, sink: &mut impl io::Write) -> Result<u64, ExportError> {
    let connection = query::current(writer, Database::Eh).map_err(ExportError::Store)?;
    let path = connection.path().ok_or(ExportError::Copy)?;
    let snapshot = Snapshot::beside(path).ok_or(ExportError::Copy)?;
    connection
        .execute("VACUUM INTO ?1", [&snapshot.path])
        .map_err(|_| ExportError::Store(Error::Unwritable))?;
    let mut file = File::open(&snapshot.path).map_err(|_| ExportError::Copy)?;
    io::copy(&mut file, sink).map_err(|_| ExportError::Copy)
}

/// The file an export is assembled in, deleted when the export ends.
struct Snapshot {
    path: String,
}

impl Snapshot {
    /// The snapshot of the database at `database`, without what an export that
    /// did not end left there; `None` when that cannot be removed.
    fn beside(database: &str) -> Option<Self> {
        let path = format!("{database}-export");
        for leftover in [path.clone(), format!("{path}-journal")] {
            match fs::remove_file(leftover) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return None,
                _ => {}
            }
        }
        Some(Self { path })
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        // Nothing to report: the next export removes what stays.
        let _ = fs::remove_file(&self.path);
    }
}
