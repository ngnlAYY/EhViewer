//! Where the application keeps its files.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::PathBuf;

use super::{Environment, Error};

/// The application id the settings file name carries.
pub const APPLICATION_ID: &str = "moe.tarsin.ehviewer.rust.prototype";

/// The paths the services open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layout {
    /// `eh.db`, the gallery and download database.
    pub database: PathBuf,
    /// The settings file, `<application id>_preferences.preferences_pb`.
    pub settings: PathBuf,
    /// The cache of pages that are being read.
    pub image_cache: PathBuf,
    /// The cache of the metadata files of galleries.
    pub info_cache: PathBuf,
    /// The scratch directory, emptied at startup.
    pub temp: PathBuf,
}

impl Layout {
    /// The paths under the directories of `environment`.
    #[must_use]
    pub fn of(environment: &Environment) -> Self {
        Self {
            database: environment.databases.join("eh.db"),
            settings: environment
                .files
                .join("datastore")
                .join(format!("{APPLICATION_ID}_preferences.preferences_pb")),
            image_cache: environment.cache.join("image_cache"),
            info_cache: environment.cache.join("spider_info_v2_1"),
            temp: environment.cache.join("temp"),
        }
    }

    /// Creates the directories above the files and the empty database file
    /// that the database opens and prepares.
    ///
    /// # Errors
    /// [`Error::Directory`] when a directory or the file cannot be created.
    pub fn create(&self) -> Result<(), Error> {
        for parent in [&self.database, &self.settings]
            .into_iter()
            .filter_map(|file| file.parent())
        {
            fs::create_dir_all(parent)?;
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.database)?;
        Ok(())
    }

    /// Empties the scratch directory, creating it when it is missing.
    ///
    /// # Errors
    /// [`Error::Directory`] when it cannot be emptied or created.
    pub fn clear_temp(&self) -> Result<(), Error> {
        if let Err(error) = fs::remove_dir_all(&self.temp)
            && error.kind() != ErrorKind::NotFound
        {
            return Err(error.into());
        }
        Ok(fs::create_dir_all(&self.temp)?)
    }
}

#[cfg(test)]
mod tests;
