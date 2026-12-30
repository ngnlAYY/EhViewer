//! `std::fs` implementations of the storage traits.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::file_rules;

use super::{Directory, Downloads, ReadSeek};
use ehviewer_locks::Locked;

/// A directory of the host file system.
#[derive(Clone, Debug)]
pub struct HostDirectory {
    path: PathBuf,
}

impl HostDirectory {
    /// The directory at `path`, which must exist.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn file(&self, name: &str) -> io::Result<PathBuf> {
        let mut components = Path::new(name).components();
        match (components.next(), components.next()) {
            (Some(std::path::Component::Normal(_)), None) => Ok(self.path.join(name)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a file name is one path component",
            )),
        }
    }
}

impl Directory for HostDirectory {
    fn names(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.path)? {
            let entry = entry?;
            // A name that is not UTF-8 cannot be passed back, so it is left out.
            if entry.file_type()?.is_file()
                && let Ok(name) = entry.file_name().into_string()
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    fn exists(&self, name: &str) -> io::Result<bool> {
        Ok(self.file(name)?.is_file())
    }

    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(File::open(self.file(name)?)?))
    }

    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>> {
        Ok(Box::new(File::open(self.file(name)?)?))
    }

    fn open_file(&self, name: &str) -> io::Result<Option<File>> {
        Ok(Some(File::open(self.file(name)?)?))
    }

    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(File::create(self.file(name)?)?))
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        fs::rename(self.file(from)?, self.file(to)?)
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        match fs::remove_file(self.file(name)?) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

/// Download directories under one root of the host file system.
///
/// A gallery's directory is named `<gid>-<title>` with the title made safe for
/// FAT; the name is chosen when the directory is first looked up and then kept
/// for the life of the value. The artists of written `ComicInfo.xml` files are
/// kept for [`HostDownloads::artists`].
#[derive(Debug)]
pub struct HostDownloads {
    root: PathBuf,
    names: Mutex<HashMap<i64, String>>,
    artists: Mutex<HashMap<i64, Vec<String>>>,
}

impl HostDownloads {
    /// Download directories under `root`, which the first directory made creates
    /// if it is missing.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            names: Mutex::default(),
            artists: Mutex::default(),
        }
    }

    /// The artists of the last `ComicInfo.xml` written for `gid`.
    #[must_use]
    pub fn artists(&self, gid: i64) -> Option<Vec<String>> {
        self.artists.locked().get(&gid).cloned()
    }

    fn dirname(&self, gallery: &GalleryItemSummary) -> String {
        let mut names = self.names.locked();
        if let Some(name) = names.get(&gallery.gallery_id) {
            return name.clone();
        }
        let name = file_rules::sanitize(&format!("{}-{}", gallery.gallery_id, gallery.title))
            .expect("a name that starts with the gallery id is not empty");
        names.insert(gallery.gallery_id, name.clone());
        name
    }
}

impl Downloads for HostDownloads {
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        let path = self.root.join(self.dirname(gallery));
        if create {
            fs::create_dir_all(&path)?;
        } else if !path.is_dir() {
            return Ok(None);
        }
        Ok(Some(Arc::new(HostDirectory::new(path))))
    }

    fn artists_written(&self, gid: i64, artists: &[String]) {
        self.artists.locked().insert(gid, artists.to_vec());
    }
}

#[cfg(test)]
mod tests;
