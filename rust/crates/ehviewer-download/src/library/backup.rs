//! Export of the library database and import of a backup copy.

use std::io::{self, Read, Write};
use std::path::Path;

use ehviewer_storage::backup::{self, ImportError};
use ehviewer_storage::writer::Platform;

use super::Library;
use crate::error::Error;
use ehviewer_locks::Locked;

impl Library {
    /// Writes a copy of the library database to `sink`, after the write-ahead
    /// log is checkpointed and the file is vacuumed. Returns the bytes
    /// written.
    ///
    /// # Errors
    /// [`Error::Io`] when the database refuses the checkpoint or the copy
    /// fails; `sink` may hold a partial copy then.
    pub fn export_database(&self, sink: &mut impl Write) -> Result<u64, Error> {
        backup::export(&mut self.database.locked(), sink)
            .map_err(|error| Error::Io(io::Error::other(error)))
    }

    /// Merges the backup copy that `source` reads into the library database
    /// and the lists: the copy is written to `scratch`, opened with
    /// `platform`, merged and deleted. What was added joins the lists even
    /// when a later step failed, as the database holds it.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] for a `scratch` that is the library database or
    /// labels that do not fit, [`Error::Io`] when the copy cannot be read or
    /// opened as a library database or the database refuses a merge; the first
    /// failure is the one returned.
    pub fn import_database(
        &self,
        source: &mut impl Read,
        scratch: &Path,
        platform: &Platform,
    ) -> Result<(), Error> {
        let (imported, outcome) =
            backup::import(&mut self.database.locked(), source, scratch, platform);
        self.adopt_imported(imported.labels, imported.downloads)?;
        outcome.map_err(|error| match error {
            ImportError::ScratchIsCurrent | ImportError::Plan => Error::InvalidInput,
            other => Error::Io(io::Error::other(other)),
        })
    }
}
