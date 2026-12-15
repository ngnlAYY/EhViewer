//! The library database as a file: export, import and the backup before an
//! update.

use std::io::Write as _;
use std::path::Path;

use ehviewer_download::Library;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_screens::env::Failure;
use ehviewer_spider::Directory;
use ehviewer_storage::writer::Platform;

/// The name of the scratch copy an import merges from, beside the database.
pub(super) const SCRATCH: &str = "tmp.db";

fn failure(error: impl std::fmt::Display) -> Failure {
    Failure::new(error.to_string())
}

/// Writes the library database to the document `target`.
pub(super) fn export(
    effects: &dyn Effects,
    library: &Library,
    target: &Uri,
) -> Result<(), Failure> {
    let mut file = effects.open_for_write(target).map_err(failure)?;
    library.export_database(&mut file).map_err(failure)?;
    file.flush().map_err(failure)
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

/// Writes the library database to the file `name` of `directory`.
pub(super) fn backup(
    library: &Library,
    directory: &dyn Directory,
    name: &str,
) -> Result<(), Failure> {
    let mut file = directory.create(name).map_err(failure)?;
    library.export_database(&mut file).map_err(failure)?;
    file.flush().map_err(failure)
}
