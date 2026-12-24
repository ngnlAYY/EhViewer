//! Where the application keeps its files.

use std::fs::{self, OpenOptions};
use std::path::PathBuf;

use crate::services::cleanup::delete_content;
use crate::services::{Environment, Error};

/// The application id the settings file name carries.
pub const APPLICATION_ID: &str = "moe.tarsin.ehviewer.rust";

/// The paths the services open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layout {
    /// `eh.db`, the gallery and download database.
    pub database: PathBuf,
    /// `search_database.db`, the recorded searches.
    pub search_database: PathBuf,
    /// The settings file, `<application id>_preferences.preferences_pb`.
    pub settings: PathBuf,
    /// `Remembered.preferences_pb`, the state screens keep across launches.
    pub remembered: PathBuf,
    /// `versions.preferences_pb`, what is known of gallery versions; neither a
    /// backup nor a database export holds it.
    pub versions: PathBuf,
    /// The cache of pages that are being read.
    pub image_cache: PathBuf,
    /// The cache of the metadata files of galleries.
    pub info_cache: PathBuf,
    /// The cache of thumbnails.
    pub thumb_cache: PathBuf,
    /// The tag translation files.
    pub tag_translations: PathBuf,
    /// The scratch directory, emptied at startup.
    pub temp: PathBuf,
    /// The downloaded update package, in the scratch directory.
    pub update_package: PathBuf,
    /// The scratch directory on shared storage, emptied at startup.
    pub external_temp: Option<PathBuf>,
    /// The crash reports, on shared storage.
    pub crash: Option<PathBuf>,
    /// The pages that failed to parse, on shared storage.
    pub parse_error: Option<PathBuf>,
}

impl Layout {
    /// The paths under the directories of `environment`.
    #[must_use]
    pub fn of(environment: &Environment) -> Self {
        Self {
            database: environment.databases.join("eh.db"),
            search_database: environment.databases.join("search_database.db"),
            settings: environment
                .files
                .join("datastore")
                .join(format!("{APPLICATION_ID}_preferences.preferences_pb")),
            remembered: environment
                .files
                .join("datastore")
                .join("Remembered.preferences_pb"),
            versions: environment.files.join("versions.preferences_pb"),
            image_cache: environment.cache.join("image_cache"),
            info_cache: environment.cache.join("spider_info_v2_1"),
            thumb_cache: environment.cache.join("thumb"),
            tag_translations: environment.files.join("tag-translations"),
            temp: environment.cache.join("temp"),
            update_package: environment.cache.join("temp").join("update.apk"),
            external_temp: environment
                .external_cache
                .as_ref()
                .map(|cache| cache.join("temp")),
            crash: environment
                .external_files
                .as_ref()
                .map(|files| files.join("crash")),
            parse_error: environment
                .external_files
                .as_ref()
                .map(|files| files.join("parse_error")),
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

    /// Empties the scratch directories, creating the ones that are missing.
    ///
    /// # Errors
    /// [`Error::Directory`] when one cannot be emptied or created; the other
    /// is still emptied.
    pub fn clear_temp(&self) -> Result<(), Error> {
        let private = delete_content(&self.temp);
        let external = self.external_temp.as_deref().map_or(Ok(()), delete_content);
        private.and(external)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
