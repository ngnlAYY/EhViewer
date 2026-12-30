//! Where the download directories live.
//!
//! A download directory is addressed by its name under the download location.
//! The Android storage adapter implements [`Location`] over the document
//! tree; [`HostLocation`] serves the host file system.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use ehviewer_spider::Directory;
use ehviewer_spider::storage::HostDirectory;

/// The root that holds one directory per download.
pub trait Location: Send + Sync {
    /// The root directory itself, whose files sit beside the download
    /// directories; `None` while the root is not a directory.
    ///
    /// # Errors
    /// Any failure to look the root up.
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>>;

    /// The names of the directories directly under the root, in sorted order;
    /// an empty list while the root is missing.
    ///
    /// # Errors
    /// Any failure to list the root.
    fn directories(&self) -> io::Result<Vec<String>>;

    /// The directory called `dirname`. With `create`, a missing directory is
    /// made; otherwise a missing one is `None`.
    ///
    /// # Errors
    /// Any failure to look up or create the directory.
    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>>;

    /// Deletes the directory called `dirname` with everything in it; a missing
    /// directory is not an error.
    ///
    /// # Errors
    /// Any failure to delete.
    fn remove(&self, dirname: &str) -> io::Result<()>;
}

/// A download location on the host file system.
#[derive(Clone, Debug)]
pub struct HostLocation {
    root: PathBuf,
}

impl HostLocation {
    /// The download directories under `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, dirname: &str) -> io::Result<PathBuf> {
        let mut components = Path::new(dirname).components();
        match (components.next(), components.next()) {
            (Some(Component::Normal(_)), None) => Ok(self.root.join(dirname)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a directory name is one path component",
            )),
        }
    }
}

impl Location for HostLocation {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        Ok(self
            .root
            .is_dir()
            .then(|| Arc::new(HostDirectory::new(self.root.clone())) as Arc<dyn Directory>))
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry?;
            // A link to a directory counts, as it does for a lookup by name.
            if !entry.path().is_dir() {
                continue;
            }
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        let path = self.path(dirname)?;
        if create {
            fs::create_dir_all(&path)?;
        } else if !path.is_dir() {
            return Ok(None);
        }
        Ok(Some(Arc::new(HostDirectory::new(path))))
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        match fs::remove_dir_all(self.path(dirname)?) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
