//! One `DataStore` 1.2.1 preferences file, as `DataStoreImpl` uses `FileStorage`
//! in a single process without a corruption handler.
//!
//! The file is read on first use and cached. A missing file reads as empty
//! preferences; one that exists but cannot be read is an I/O error
//! (`FileReadScope`). An update that leaves the preferences equal writes nothing.
//! Otherwise the parent directories are created and the document is written to
//! `<file>.tmp`, synced and renamed over the file, with no lock file and no
//! directory sync (`FileStorageConnection`). `DataStoreImpl` caches the new value
//! after syncing the scratch file and before the rename, so a failed rename keeps
//! the new value cached, while a failure before it leaves the cache stale and the
//! next access rereads the file. The scratch file is removed after either failure.

use crate::preferences::{self, Preferences, Value};
use std::{
    fmt, fs,
    io::{self, Read as _, Write as _},
    path::{Path, PathBuf},
};

/// Why the file could not be read or written; never contains paths or values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The content is not a preferences document (`CorruptionException`).
    Corrupt(preferences::Error),
    /// A filesystem operation failed (`IOException`).
    Io(io::ErrorKind),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Corrupt(error) => error.fmt(f),
            Self::Io(kind) => write!(f, "Preferences file I/O failed: {kind}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// A preferences file and its cached content.
pub struct PreferencesFile {
    path: PathBuf,
    scratch: PathBuf,
    cache: Option<Preferences>,
}

impl fmt::Debug for PreferencesFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PreferencesFile([redacted])")
    }
}

impl PreferencesFile {
    /// The file at `path`; nothing is read until first use.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut scratch = path.clone().into_os_string();
        scratch.push(".tmp");
        Self {
            path,
            scratch: scratch.into(),
            cache: None,
        }
    }

    /// The current preferences, read from the file unless cached.
    ///
    /// # Errors
    /// [`Error::Corrupt`] for undecodable content, [`Error::Io`] when the file
    /// exists but cannot be read. Neither is cached; the next call reads again.
    pub fn data(&mut self) -> Result<&Preferences, Error> {
        let current = match self.cache.take() {
            Some(current) => current,
            None => read(&self.path)?,
        };
        Ok(self.cache.insert(current))
    }

    /// `updateData`: stores `next` unless it equals the current preferences.
    /// Returns whether the file was written.
    ///
    /// # Errors
    /// What [`Self::data`] returns, or [`Error::Io`] when writing fails.
    pub fn update(&mut self, next: Preferences) -> Result<bool, Error> {
        if *self.data()? == next {
            return Ok(false);
        }
        self.write(next)?;
        Ok(true)
    }

    /// `SharedPreferencesMigration.migrate` for all keys: appends each legacy
    /// entry whose key is absent, in the given order, then updates like
    /// [`Self::update`].
    ///
    /// # Errors
    /// What [`Self::update`] returns.
    pub fn migrate_shared_preferences(
        &mut self,
        legacy: impl IntoIterator<Item = (String, Value)>,
    ) -> Result<bool, Error> {
        let current = self.data()?;
        let mut next = current.clone();
        for (key, value) in legacy {
            if current.get(&key).is_none() {
                next.set(key, value);
            }
        }
        self.update(next)
    }

    fn write(&mut self, next: Preferences) -> Result<(), Error> {
        create_parent_directories(&self.path)?;
        if let Err(error) = write_synced(&self.scratch, &next.encode()) {
            // The version moved on without the cache, so the next access rereads.
            self.cache = None;
            self.discard_scratch();
            return Err(error.into());
        }
        self.cache = Some(next);
        if self.scratch.exists()
            && let Err(error) = fs::rename(&self.scratch, &self.path)
        {
            self.discard_scratch();
            return Err(error.into());
        }
        Ok(())
    }

    fn discard_scratch(&self) {
        if self.scratch.exists() {
            // Like `File.delete`, a failed removal goes unreported.
            let _ = fs::remove_file(&self.scratch);
        }
    }
}

/// `FileReadScope.readData`: an open failure reads as empty preferences when the
/// file does not exist, and is retried once when it does.
fn read(path: &Path) -> Result<Preferences, Error> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(_) if !path.exists() => return Ok(Preferences::default()),
        Err(_) => fs::File::open(path)?,
    };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Preferences::decode(&bytes).map_err(Error::Corrupt)
}

/// `File.createParentDirectories`: `mkdirs` on the absolute path's parent, then
/// require a directory (a root path has none).
fn create_parent_directories(path: &Path) -> Result<(), Error> {
    let absolute = std::path::absolute(path)?;
    let parent = absolute.parent();
    let created = parent.map(fs::create_dir_all);
    if parent.is_some_and(Path::is_dir) {
        return Ok(());
    }
    let kind = match created {
        Some(Err(error)) => error.kind(),
        _ => io::ErrorKind::NotADirectory,
    };
    Err(Error::Io(kind))
}

/// `FileWriteScope.writeData`: truncate or create, write, `fsync`.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
