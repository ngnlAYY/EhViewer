//! `EhDB.exportDB`: compact the current `EhDatabase` and copy its file.
//!
//! The original runs `PRAGMA wal_checkpoint(FULL)` and `VACUUM` on Room's writer
//! connection outside any transaction (`useWriterConnection`), then copies the
//! main database file (`getDatabasePath("eh.db") sendTo file`). [`export`] does
//! the same on a writer and streams the file to the caller's sink; choosing and
//! opening the destination stays with the caller. In WAL mode `VACUUM` writes
//! into the WAL after that checkpoint, so the copied main file holds the vacuumed
//! pages only when `VACUUM`'s commit crossed `wal_autocheckpoint`; the rows are
//! the same either way. [`import`] ports `EhDB.importDB`.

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

/// `EhDB.exportDB`: checkpoint the WAL, `VACUUM`, then copy the main file into
/// `sink`. Returns the number of bytes copied.
///
/// # Errors
///
/// [`ExportError::Store`] before anything is copied, [`ExportError::Copy`] while
/// copying.
pub fn export(writer: &mut Writer, sink: &mut impl io::Write) -> Result<u64, ExportError> {
    let connection = query::current(writer, Database::Eh).map_err(ExportError::Store)?;
    let unwritable = |_| ExportError::Store(Error::Unwritable);
    // The checkpoint answers one row (busy, log, checkpointed); Room ignores it.
    connection
        .query_row("PRAGMA wal_checkpoint(FULL)", [], |_| Ok(()))
        .map_err(unwritable)?;
    connection.execute_batch("VACUUM").map_err(unwritable)?;
    let path = connection.path().ok_or(ExportError::Copy)?;
    let mut file = File::open(path).map_err(|_| ExportError::Copy)?;
    io::copy(&mut file, sink).map_err(|_| ExportError::Copy)
}
