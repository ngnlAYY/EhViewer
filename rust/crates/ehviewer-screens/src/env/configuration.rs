//! What the settings screens need of the host: the stored settings, the
//! account's controls, the maintenance steps, the updater and the download
//! location.

use ehviewer_domain::settings::catalog::Setting;
use ehviewer_effects::request::Uri;

pub use ehviewer_screen_rules::advanced::Page as FavoritesPage;

use super::{Failure, Work};

/// The build the about page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Build {
    /// The repository, `owner/name`.
    pub repository: String,
    /// The version name.
    pub version_name: String,
    /// The commit the build was made from.
    pub commit_sha: String,
    /// The time of the commit, as the page shows it.
    pub commit_time: String,
}

/// A release the updater found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Offer {
    /// The version name.
    pub version: String,
    /// What the release changes.
    pub changelog: String,
    /// Where the package is downloaded.
    pub link: String,
}

/// What removing the default download directory left.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cleared {
    /// Whether the directory is kept because it holds files.
    pub kept: bool,
    /// Whether the download location is the default directory.
    pub at_default: bool,
}

/// One backup of the cloud favorites: its pages, one at a time.
pub trait Backup: Send + Sync {
    /// Loads the first page, or the page after the loaded one when `next`.
    fn load(&self, next: bool) -> Work<Result<FavoritesPage, Failure>>;

    /// Stores the loaded page's galleries as local favorites.
    fn store(&self) -> Work<Result<(), Failure>>;
}

/// The settings screens' side of the host.
pub trait Configuration: Send + Sync {
    /// The flag stored under `setting`, or its default.
    fn flag(&self, setting: Setting) -> bool;

    /// The number stored under `setting`, or its default.
    fn number(&self, setting: Setting) -> i32;

    /// The text stored under `setting`.
    fn text(&self, setting: Setting) -> Option<String>;

    /// A number that moves with every write of a stored setting, so that what
    /// follows settings reads them again only then.
    fn revision(&self) -> u64;

    /// Has every later write of a stored setting call `notify`, on the thread
    /// that wrote. The first call decides.
    fn on_change(&self, notify: fn());

    /// Stores a flag.
    ///
    /// # Errors
    /// [`Failure`] when the settings cannot be written.
    fn set_flag(&self, setting: Setting, value: bool) -> Result<(), Failure>;

    /// Stores a number.
    ///
    /// # Errors
    /// [`Failure`] when the settings cannot be written.
    fn set_number(&self, setting: Setting, value: i32) -> Result<(), Failure>;

    /// Whether the account is signed in.
    fn signed_in(&self) -> bool;

    /// The identity cookies as names and values, for the sign-out dialog.
    fn identity_cookies(&self) -> Vec<(String, String)>;

    /// Whether the cookie of the site's restricted gallery host is set.
    fn has_igneous(&self) -> bool;

    /// Signs out.
    fn sign_out(&self) -> Work<Result<(), Failure>>;

    /// Clears the cookie of the site's restricted gallery host.
    fn clear_igneous(&self);

    /// The names of the cloud favorite slots, in order.
    fn favorite_names(&self) -> Vec<String>;

    /// Stores the gallery site and reads the new site's settings page.
    fn set_gallery_site(&self, site: i32) -> Work<Result<(), Failure>>;

    /// Stores whether the daily event check runs and at which second of the
    /// day, and schedules it.
    ///
    /// # Errors
    /// [`Failure`] when the settings or the scheduler refuse.
    fn request_news(&self, enabled: bool, second_of_day: i32) -> Result<(), Failure>;

    /// Stores whether crash reports are written and applies it.
    ///
    /// # Errors
    /// [`Failure`] when the settings cannot be written.
    fn set_save_crash_log(&self, enabled: bool) -> Result<(), Failure>;

    /// Clears the recorded searches.
    fn clear_search_history(&self) -> Work<Result<(), Failure>>;

    /// Whether the tag dictionary translates to the language, loaded or not.
    fn tags_translatable(&self) -> bool;

    /// The language tags the application is translated into.
    fn languages(&self) -> Vec<String>;

    /// The time as a file name carries it.
    fn file_stamp(&self) -> String;

    /// Writes the logs to the document.
    fn dump_log(&self, document: Uri) -> Work<Result<(), Failure>>;

    /// Exports the database to the document.
    fn export_database(&self, document: Uri) -> Work<Result<(), Failure>>;

    /// Imports the database the document holds.
    fn import_database(&self, document: Uri) -> Work<Result<(), Failure>>;

    /// A new backup of the cloud favorites.
    fn favorites_backup(&self) -> Box<dyn Backup>;

    /// The build the about page shows.
    fn build(&self) -> Build;

    /// Checks for a release, whatever the interval when `force`.
    fn check_update(&self, force: bool) -> Work<Result<Option<Offer>, Failure>>;

    /// Exports the database next to the downloads.
    fn backup_database(&self) -> Work<Result<(), Failure>>;

    /// Downloads the package of `offer`.
    fn download_update(&self, offer: Offer) -> Work<Result<(), Failure>>;

    /// Installs the downloaded package. Where the application may not install
    /// packages yet, the platform opens the screen that allows it and the
    /// install goes on when the activity resumes with the permission given.
    fn install_update(&self) -> Work<Result<(), Failure>>;

    /// The activity resumed.
    fn resumed(&self);

    /// The download location as the screen shows it.
    fn shown_location(&self) -> String;

    /// Whether the download location is an existing directory.
    fn download_location_valid(&self) -> Work<bool>;

    /// Removes the default download directory if it is empty.
    fn clear_default_directory(&self) -> Cleared;

    /// Whether the platform is older than Android 10, where the app may ask
    /// for storage access instead of a picker.
    fn old_platform(&self) -> bool;

    /// Whether the platform draws images held in graphics memory, which the
    /// hardware bitmap threshold bounds.
    fn hardware_bitmaps(&self) -> bool;

    /// Makes the picked document tree the download location once it proves a
    /// writable directory.
    fn use_tree(&self, tree: Uri) -> Work<Result<(), Failure>>;

    /// Makes the app directory on external storage the download location.
    fn use_app_directory(&self) -> Work<Result<(), Failure>>;

    /// Releases the persisted document permissions.
    fn release_permissions(&self);

    /// Makes the default directory the download location and takes in the
    /// downloads it holds.
    fn use_default_directory(&self) -> Work<()>;
}
