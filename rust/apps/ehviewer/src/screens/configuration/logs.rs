//! The log dump: a zip of what the application wrote and the device's log.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::services::SystemLog;
use crate::services::crash::Info;

/// Writes the zip to `sink`: every file of each of `directories` under its
/// own name, in the order of the names, then `logcat-<stamp>.txt` with the
/// package and device facts followed by the device's log, when the platform
/// has one. A directory that does not exist has no files.
///
/// # Errors
/// The failure to read a file or to write `sink`.
pub(super) fn dump(
    sink: impl Write,
    directories: &[&Path],
    stamp: &str,
    info: &Info,
    system: Option<&dyn SystemLog>,
) -> io::Result<()> {
    let mut zip = ZipWriter::new_stream(sink);
    let options = SimpleFileOptions::default();
    for directory in directories {
        for path in files(directory)? {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            zip.start_file(name.unwrap_or_default(), options)?;
            io::copy(&mut fs::File::open(&path)?, &mut zip)?;
        }
    }
    zip.start_file(format!("logcat-{stamp}.txt"), options)?;
    zip.write_all(info.render().as_bytes())?;
    if let Some(system) = system {
        system.dump(&mut zip)?;
    }
    zip.finish()?;
    Ok(())
}

/// The files of `directory` in the order of their names; none for a
/// directory that is missing.
fn files(directory: &Path) -> io::Result<Vec<std::path::PathBuf>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}
