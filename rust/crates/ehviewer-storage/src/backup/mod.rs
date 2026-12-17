//! Export of the library database and import of a backup copy.
//!
//! [`export`] runs `PRAGMA wal_checkpoint(FULL)` and `VACUUM` on a writer
//! outside any transaction, then streams the main database file to the
//! caller's sink; choosing and opening the destination stays with the caller. In
//! WAL mode `VACUUM` writes into the WAL after that checkpoint, so the copied
//! main file holds the vacuumed pages only when `VACUUM`'s commit crossed
//! `wal_autocheckpoint`; the rows are the same either way. [`import`] merges a
//! backup copy into the current database.

use crate::{
    query::{self, Error},
    writer::Writer,
};
use ehviewer_database::schema::Database;
use std::{fmt, fs::File, io};

mod import;
pub use import::{ImportError, Imported, import};

#[cfg(test)]
mod tests;

/// Redacted export failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportError {
    /// The store is not the current `EhDatabase`, or `SQLite` refused the
    /// checkpoint or `VACUUM`; nothing was copied.
    Store(Error),
    /// Reading the database file or writing the sink failed; the sink may hold a
    /// partial copy.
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

/// Checkpoints the WAL, runs `VACUUM`, then copies the main file into
/// `sink`. Returns the number of bytes copied.
///
/// # Errors
///
/// [`ExportError::Store`] before anything is copied, [`ExportError::Copy`] while
/// copying.
pub fn export(writer: &mut Writer, sink: &mut impl io::Write) -> Result<u64, ExportError> {
    let connection = query::current(writer, Database::Eh).map_err(ExportError::Store)?;
    let unwritable = |_| ExportError::Store(Error::Unwritable);
    // The checkpoint answers one row (busy, log, checkpointed) that is not needed.
    connection
        .query_row("PRAGMA wal_checkpoint(FULL)", [], |_| Ok(()))
        .map_err(unwritable)?;
    connection.execute_batch("VACUUM").map_err(unwritable)?;
    let path = connection.path().ok_or(ExportError::Copy)?;
    let mut file = File::open(path).map_err(|_| ExportError::Copy)?;
    io::copy(&mut file, sink).map_err(|_| ExportError::Copy)
}
