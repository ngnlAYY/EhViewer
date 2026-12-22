//! The archive a download holds and the archive passwords the user saved.

use std::fs::File;
use std::io::{self, Seek, SeekFrom};
use std::path::Path;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::settings::catalog;
use ehviewer_download::Library;
use ehviewer_download::archive::find_archive;
use ehviewer_preferences::preferences::{PreferenceSet, Value};
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_spider::{Directory, Downloads};

use super::super::settings_read;

const ARCHIVE_PASSWORDS: &str = catalog::ARCHIVE_PASSWDS.key;

/// The archive of the download of `gallery`: its open file and its name, or
/// `None` when the gallery has no download directory or the directory holds no
/// archive. A directory that only streams its files is copied into `temp` first.
pub(super) fn archive_of(
    library: &Library,
    gallery: &GalleryItemSummary,
    temp: Option<&Path>,
) -> io::Result<Option<(File, String)>> {
    let listed = library
        .item(gallery.gallery_id)
        .is_some_and(|item| item.dirname.is_some());
    if !listed {
        return Ok(None);
    }
    match library.directory(gallery, false)? {
        Some(directory) => archive_in(directory.as_ref(), gallery.gallery_id, temp),
        None => Ok(None),
    }
}

/// The archive of the gallery `gallery_id` in its download `directory`.
pub(super) fn archive_in(
    directory: &dyn Directory,
    gallery_id: i64,
    temp: Option<&Path>,
) -> io::Result<Option<(File, String)>> {
    let Some(name) = find_archive(directory, gallery_id)? else {
        return Ok(None);
    };
    let file = match directory.open_file(&name)? {
        Some(file) => file,
        None => copy_out(directory, &name, temp)?,
    };
    Ok(Some((file, name)))
}

/// A private copy of `name`, open for reading; the copy has no name once it is
/// open.
pub(super) fn copy_out(
    directory: &dyn Directory,
    name: &str,
    temp: Option<&Path>,
) -> io::Result<File> {
    let temp = temp.ok_or_else(|| io::Error::other("there is no temporary directory"))?;
    std::fs::create_dir_all(temp)?;
    let path = temp.join(format!("{name}.open"));
    let mut copy = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    let copied =
        io::copy(&mut directory.open(name)?, &mut copy).and_then(|_| copy.seek(SeekFrom::Start(0)));
    // The open file keeps its content; a copy that cannot be removed is left
    // to the temporary directory's cleaning.
    drop(std::fs::remove_file(&path));
    copied.map(|_| copy)
}

/// The passwords the user saved, in the order they were saved.
pub(super) fn saved_passwords(settings: &SharedPreferences) -> Vec<String> {
    settings_read::read(settings, |preferences| {
        match preferences.get(ARCHIVE_PASSWORDS) {
            Some(Value::StringSet(passwords)) => passwords.iter().map(str::to_owned).collect(),
            _ => Vec::new(),
        }
    })
}

/// Saves `password`, which an archive accepted.
pub(super) fn save_password(settings: &SharedPreferences, password: &str) {
    if let Err(error) = settings.change(|preferences| {
        let mut passwords = match preferences.get(ARCHIVE_PASSWORDS) {
            Some(Value::StringSet(passwords)) => passwords.clone(),
            _ => PreferenceSet::default(),
        };
        passwords.insert(password.to_owned());
        preferences.set(ARCHIVE_PASSWORDS.to_owned(), Value::StringSet(passwords));
    }) {
        log::error!("archive passwords: {error}");
    }
}
