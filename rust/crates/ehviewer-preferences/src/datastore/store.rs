//! One `DataStore` 1.2.1 preferences file, as `DataStoreImpl` uses `FileStorage`
//! and `SingleProcessCoordinator` without a corruption handler.
//!
//! A missing file reads as empty preferences; one that exists but cannot be read
//! is an I/O error (`FileReadScope`). Initialization starts from what the file
//! holds ([`PreferencesFile::read`]) and writes only when the result differs
//! from that. A write creates the parent directories, then writes
//! `<file>.tmp`, syncs it and renames it over the file, with no lock file and no
//! directory sync (`FileStorageConnection`). The scratch file is removed after
//! a failed write or rename.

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

/// A preferences file.
pub struct PreferencesFile {
    path: PathBuf,
    scratch: PathBuf,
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
        }
    }

    /// `readDataOrHandleCorruption`: the file's content now.
    ///
    /// # Errors
    /// [`Error::Corrupt`] for undecodable content, [`Error::Io`] when the file
    /// exists but cannot be read.
    pub fn read(&self) -> Result<Preferences, Error> {
        read(&self.path)
    }

    /// Initialization from imported entries, starting from `current`, what
    /// [`Self::read`] returned: appends each imported entry
    /// whose key `current` lacks, in the given order, and writes the result
    /// unless it equals `current`. Returns whether it wrote.
    ///
    /// # Errors
    /// [`Error::Io`] when writing fails.
    pub fn initialize(
        &self,
        current: &Preferences,
        imported: impl IntoIterator<Item = (String, Value)>,
    ) -> Result<bool, Error> {
        let mut next = current.clone();
        for (key, value) in imported {
            if current.get(&key).is_none() {
                next.set(key, value);
            }
        }
        let changed = next != *current;
        if changed {
            self.store(&next)?;
        }
        Ok(changed)
    }

    /// `DataStoreImpl.writeData`.
    pub(super) fn store(&self, next: &Preferences) -> Result<(), Error> {
        create_parent_directories(&self.path)?;
        if let Err(error) = write_synced(&self.scratch, &next.encode()) {
            self.discard_scratch();
            return Err(error.into());
        }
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
