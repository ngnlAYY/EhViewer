//! One preferences file shared by every part of the application.
//!
//! The services that read and write settings hold clones of one
//! [`SharedPreferences`], so a value one of them writes is read by the others
//! at once and they never race over the scratch file.

use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::preferences::Preferences;
use crate::store::{Error, PreferencesFile};

/// A [`PreferencesFile`] behind a lock; clones share the file and its cache.
#[derive(Clone)]
pub struct SharedPreferences {
    file: Arc<Mutex<PreferencesFile>>,
}

impl fmt::Debug for SharedPreferences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedPreferences([redacted])")
    }
}

impl From<PreferencesFile> for SharedPreferences {
    fn from(file: PreferencesFile) -> Self {
        Self {
            file: Arc::new(Mutex::new(file)),
        }
    }
}

impl SharedPreferences {
    /// The file at `path`; nothing is read until first use.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        PreferencesFile::new(path).into()
    }

    /// The preferences now: the cached content, else the file's.
    ///
    /// # Errors
    /// What [`PreferencesFile::data`] returns.
    pub fn read(&self) -> Result<Preferences, Error> {
        self.lock().data().cloned()
    }

    /// Borrows the current preferences without cloning the map.
    ///
    /// # Errors
    /// What [`PreferencesFile::data`] returns.
    pub fn with<R>(&self, read: impl FnOnce(&Preferences) -> R) -> Result<R, Error> {
        Ok(read(self.lock().data()?))
    }

    /// Applies `edit` to what the file holds (`transformAndWrite`) and writes
    /// and caches the result when it differs. Returns whether it wrote.
    ///
    /// # Errors
    /// [`Error`] when the file cannot be read or written.
    pub fn change(&self, edit: impl FnOnce(&mut Preferences)) -> Result<bool, Error> {
        let mut file = self.lock();
        let current = file.read()?;
        let mut next = current.clone();
        edit(&mut next);
        file.update(&current, &next)
    }

    fn lock(&self) -> MutexGuard<'_, PreferencesFile> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
