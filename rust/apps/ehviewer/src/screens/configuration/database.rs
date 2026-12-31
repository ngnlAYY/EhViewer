//! The library database as a file: export, import and the backup before an
//! update.

use std::io::{self, Write};
use std::path::Path;

use ehviewer_download::Library;
use ehviewer_effects::document::DocumentWriter;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_screens::env::Failure;
use ehviewer_spider::Directory;
use ehviewer_storage::writer::Platform;

use super::super::failure::failure;

/// The name of the scratch copy an import merges from, beside the database.
pub(super) const SCRATCH: &str = "tmp.db";

/// A document that is opened, and so truncated, by the first byte written to
/// it.
struct Document<'a> {
    effects: &'a dyn Effects,
    target: &'a Uri,
    file: Option<DocumentWriter>,
    refused: Option<io::Error>,
}

impl Write for Document<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let file = if let Some(file) = &mut self.file {
            file
        } else {
            match self.effects.open_for_write(self.target) {
                Ok(file) => self.file.insert(file),
                Err(error) => {
                    let kind = error.kind();
                    self.refused = Some(error);
                    return Err(kind.into());
                }
            }
        };
        file.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

/// Writes the library database to the document `target`. The document stays
/// as it was when the database cannot be copied, and is removed when writing
/// it fails.
pub(super) fn export(
    effects: &dyn Effects,
    library: &Library,
    target: &Uri,
) -> Result<(), Failure> {
    let mut document = Document {
        effects,
        target,
        file: None,
        refused: None,
    };
    let exported = library
        .export_database(&mut document)
        .map_err(failure)
        .and_then(|_| document.flush().map_err(failure));
    let Document { file, refused, .. } = document;
    let opened = file.is_some();
    // Closed here, so that a document its provider refuses is removed too.
    let exported = match file {
        Some(file) => exported.and_then(|()| file.finish().map_err(failure)),
        None => exported,
    };
    if let Some(error) = refused {
        return Err(failure(error));
    }
    if exported.is_err()
        && opened
        && let Err(error) = effects.delete_document(target)
    {
        log::warn!("document not removed: {error}");
    }
    exported
}

/// Merges the database in the document `source` into the library, through the
/// scratch copy `scratch`.
pub(super) fn import(
    effects: &dyn Effects,
    library: &Library,
    source: &Uri,
    scratch: &Path,
    platform: &Platform,
) -> Result<(), Failure> {
    let mut file = effects.open_for_read(source).map_err(failure)?;
    library
        .import_database(&mut file, scratch, platform)
        .map_err(failure)
}

pub(super) fn backup(
    library: &Library,
    directory: &dyn Directory,
    name: &str,
) -> Result<(), Failure> {
    let mut file = directory.create(name).map_err(failure)?;
    let written = library
        .export_database(&mut file)
        .map_err(failure)
        .and_then(|_| file.flush().map_err(failure));
    drop(file);
    if written.is_err()
        && let Err(error) = directory.delete(name)
    {
        log::warn!("backup not removed: {error}");
    }
    written
}
