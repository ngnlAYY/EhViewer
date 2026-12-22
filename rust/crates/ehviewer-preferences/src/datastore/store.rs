//! One `DataStore` 1.2.1 preferences file, as `DataStoreImpl` uses `FileStorage`
//! and `SingleProcessCoordinator` without a corruption handler.
//!
//! A missing file reads as empty preferences; one that exists but cannot be read
//! is an I/O error (`FileReadScope`). `transformAndWrite` and initialization read
//! the file itself, never the cache ([`PreferencesFile::read`]), and write only
//! when the result differs from what they read. A write creates the parent
//! directories, counts a new version, then writes `<file>.tmp`, syncs it and
//! renames it over the file, with no lock file and no directory sync
//! (`FileStorageConnection`). An update caches the new value after syncing the
//! scratch file and before the rename, so a failed rename keeps it cached, while a
//! failure before that leaves the cache behind the version and the next access
//! rereads the file. The scratch file is removed after either failure.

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

/// A preferences file, its cached content and its version.
pub struct PreferencesFile {
    path: PathBuf,
    scratch: PathBuf,
    cache: Option<Preferences>,
    version: i32,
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
            version: 0,
        }
    }

    /// `SingleProcessCoordinator.getVersion`: how many writes have begun, wrapping
    /// like `AtomicInt`.
    #[must_use]
    pub fn version(&self) -> i32 {
        self.version
    }

    /// `readDataAndUpdateCache` holding the lock: the cached preferences, else the
    /// file's, which are then cached.
    ///
    /// # Errors
    /// What [`Self::read`] returns; nothing is cached and the next call reads again.
    pub fn data(&mut self) -> Result<&Preferences, Error> {
        let current = match self.cache.take() {
            Some(current) => current,
            None => self.read()?,
        };
        Ok(self.cache.insert(current))
    }

    /// `readDataOrHandleCorruption`: the file's content now, leaving the cache alone.
    ///
    /// # Errors
    /// [`Error::Corrupt`] for undecodable content, [`Error::Io`] when the file
    /// exists but cannot be read.
    pub fn read(&self) -> Result<Preferences, Error> {
        read(&self.path)
    }

    /// The rest of `transformAndWrite` once the transform turned `current`, what
    /// [`Self::read`] returned, into `next`: writes and caches `next` unless they
    /// are equal. Returns whether it wrote.
    ///
    /// # Errors
    /// [`Error::Io`] when writing fails.
    pub fn update(&mut self, current: &Preferences, next: &Preferences) -> Result<bool, Error> {
        if current == next {
            return Ok(false);
        }
        self.write(next, true)?;
        Ok(true)
    }

    /// The cached preferences; [`None`] when the next access reads the file.
    #[must_use]
    pub fn cached(&self) -> Option<&Preferences> {
        self.cache.as_ref()
    }

    /// Initialization from imported entries, starting from `current`, what
    /// [`Self::read`] returned: appends each imported entry
    /// whose key `current` lacks, in the given order, and writes the result
    /// without caching it unless it equals `current`. Then the result is cached
    /// as initialization ends. A failure leaves nothing cached, since
    /// initialization runs again, rereading the file. Returns whether it wrote.
    ///
    /// # Errors
    /// [`Error::Io`] when writing fails.
    pub fn initialize(
        &mut self,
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
        if changed && let Err(error) = self.write(&next, false) {
            self.cache = None;
            return Err(error);
        }
        self.cache = Some(next);
        Ok(changed)
    }

    /// Writes `next` for a caller that keeps the content itself.
    pub(super) fn store(&mut self, next: &Preferences) -> Result<(), Error> {
        self.write(next, false)
    }

    /// `DataStoreImpl.writeData`; `cache` is its `updateCache`.
    fn write(&mut self, next: &Preferences, cache: bool) -> Result<(), Error> {
        create_parent_directories(&self.path)?;
        self.version = self.version.wrapping_add(1);
        if let Err(error) = write_synced(&self.scratch, &next.encode()) {
            // The version moved on without the cache, so the next access rereads.
            self.cache = None;
            self.discard_scratch();
            return Err(error.into());
        }
        if cache {
            self.cache = Some(next.clone());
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
