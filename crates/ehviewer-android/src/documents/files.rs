//! The file system as a [`DocumentStore`], for plain paths.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use ehviewer_spider::storage::ReadSeek;

use super::{DocumentStore, Entry, Kind, check_name};

/// A [`DocumentStore`] whose identifiers are absolute paths.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileStore;

impl DocumentStore for FileStore {
    fn children(&self, directory: &str) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let kind = if entry.file_type()?.is_dir() {
                Kind::Directory
            } else {
                Kind::File
            };
            entries.push(Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                id: entry.path().to_string_lossy().into_owned(),
                kind,
            });
        }
        Ok(entries)
    }

    fn is_directory(&self, document: &str) -> bool {
        Path::new(document).is_dir()
    }

    fn create_file(&self, directory: &str, name: &str, _mime: &str) -> io::Result<String> {
        check_name(name)?;
        let path = Path::new(directory).join(name);
        File::create_new(&path)?;
        Ok(path.to_string_lossy().into_owned())
    }

    fn create_directory(&self, directory: &str, name: &str) -> io::Result<String> {
        check_name(name)?;
        let path = Path::new(directory).join(name);
        fs::create_dir(&path)?;
        Ok(path.to_string_lossy().into_owned())
    }

    fn rename(&self, document: &str, name: &str) -> io::Result<String> {
        check_name(name)?;
        let from = Path::new(document);
        let to = from.with_file_name(name);
        fs::rename(from, &to)?;
        Ok(to.to_string_lossy().into_owned())
    }

    fn delete(&self, document: &str) -> io::Result<()> {
        let path = Path::new(document);
        if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
    }

    fn reader(&self, document: &str) -> io::Result<Box<dyn ReadSeek>> {
        Ok(Box::new(File::open(document)?))
    }

    fn writer(&self, document: &str) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(File::create(document)?))
    }
}

#[cfg(test)]
mod tests;
