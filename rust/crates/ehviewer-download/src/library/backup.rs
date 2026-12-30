//! Export of the library database and import of a backup copy.

use std::io::{self, Read, Write};
use std::path::Path;

use ehviewer_storage::backup::{self, ImportError};
use ehviewer_storage::writer::Platform;

use super::Library;
use crate::error::Error;
use ehviewer_locks::Locked;

impl Library {
    /// Writes a compact copy of the library database, holding everything
    /// committed, to `sink`. Returns the bytes written.
    ///
    /// # Errors
    /// [`Error::Io`] when the database cannot write the copy or the copy
    /// fails; `sink` may hold a partial copy then.
    pub fn export_database(&self, sink: &mut impl Write) -> Result<u64, Error> {
        // The copy is taken into memory, so the database is free while the
        // sink, which may be slow, is written.
        let mut copy = Vec::new();
        backup::export(&mut self.database.locked(), &mut copy)
            .map_err(|error| Error::Io(io::Error::other(error)))?;
        sink.write_all(&copy).map_err(Error::Io)?;
        Ok(u64::try_from(copy.len()).unwrap_or(u64::MAX))
    }

    /// Merges the backup copy that `source` reads into the library database
    /// and the lists: the copy is written to `scratch`, opened with
    /// `platform`, merged and deleted. What was added joins the lists even
    /// when a later step failed, as the database holds it.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] for a `scratch` that is the library database or
    /// labels that do not fit, [`Error::Io`] when the copy cannot be read or
    /// opened as a library database or the database refuses a merge, and the
    /// error of reading the settings.
    pub fn import_database(
        &self,
        source: &mut impl Read,
        scratch: &Path,
        platform: &Platform,
    ) -> Result<(), Error> {
        let (imported, outcome) =
            backup::import(&mut self.database.locked(), source, scratch, platform);
        let adopted = self.adopt_imported(imported.labels, imported.downloads);
        outcome
            .map_err(|error| match error {
                ImportError::ScratchIsCurrent | ImportError::Plan => Error::InvalidInput,
                other => Error::Io(io::Error::other(other)),
            })
            .and(adopted)
    }
}
