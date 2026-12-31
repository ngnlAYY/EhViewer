//! Export of the library database and import of a backup copy.

use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::Path;
use std::sync::Arc;

use ehviewer_storage::backup::{self, ImportError, Restored};
use ehviewer_storage::downloads;
use ehviewer_storage::writer::Platform;

use super::{Library, ordering};
use crate::error::Error;
use crate::event::Event;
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
    /// and the lists: the copy is written to `scratch`, by way of a file
    /// beside it, opened with `platform`, merged and deleted. What was added
    /// or restored shows in the lists even when a later step failed, as the
    /// database holds it.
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
        // The source may be slow, so the database is free while it is read.
        let mut copy = staged(source, &scratch.with_extension("source")).map_err(Error::Io)?;
        let (imported, outcome) =
            backup::import(&mut self.database.locked(), &mut copy, scratch, platform);
        let adopted = self.adopt_imported(imported.labels, imported.downloads);
        // After the new labels have joined, which a restored download may carry.
        let restored = self.adopt_restored(imported.restored);
        outcome
            .map_err(|error| match error {
                ImportError::ScratchIsCurrent | ImportError::Plan => Error::InvalidInput,
                other => Error::Io(io::Error::other(other)),
            })
            .and(adopted)
            .and(restored)
    }

    /// Gives the listed downloads that a backup import restored their label,
    /// time and artists, puts them in their place and reports each as changed.
    /// Their rows are written again from the list: a state write that waited
    /// for the import has stored the label and time from before it.
    fn adopt_restored(&self, restored: Vec<Restored>) -> Result<(), Error> {
        let settings = self.settings();
        let mut changed = Vec::new();
        let stored = {
            let mut lists = self.lists();
            for Restored { download, artists } in restored {
                if let Some(item) = lists.get_mut(download.gid) {
                    item.label = download.label;
                    item.time = download.time;
                    if !artists.is_empty() {
                        item.artists = artists;
                    }
                    changed.push(Arc::new(item.clone()));
                }
            }
            if !changed.is_empty()
                && let Ok(settings) = &settings
            {
                ordering::arrange(&mut lists.items, *settings);
                lists.rebuild_index();
            }
            let rows: Vec<_> = changed.iter().map(|item| item.download_row()).collect();
            self.write(|database| downloads::update_downloads(database, &rows))
        };
        for item in changed {
            self.emit(&Event::Changed(item));
        }
        stored.and(settings.map(drop))
    }
}

/// What `source` holds, in a file made at `path` that lasts as long as its
/// handle: the name is gone before the first byte is written.
fn staged(source: &mut impl Read, path: &Path) -> io::Result<File> {
    let mut copy = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    fs::remove_file(path)?;
    io::copy(source, &mut copy)?;
    copy.rewind()?;
    Ok(copy)
}
