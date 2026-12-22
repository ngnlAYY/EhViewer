//! The download location the settings name.

use ehviewer_domain::settings::catalog;
use ehviewer_download::{HostLocation, Location};
use ehviewer_locks::Locked;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ehviewer_preferences::preferences::{Preferences, Value};
use url::Url;

use crate::services::Error;

const SCHEME: &str = catalog::DOWNLOAD_SCHEME.key;
const AUTHORITY: &str = catalog::DOWNLOAD_AUTHORITY.key;
const PATH: &str = catalog::DOWNLOAD_PATH.key;
const QUERY: &str = catalog::DOWNLOAD_QUERY.key;
const FRAGMENT: &str = catalog::DOWNLOAD_FRAGMENT.key;

/// Where downloads are stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Target {
    /// A directory of the file system.
    Directory(PathBuf),
    /// A document tree, by its URI.
    Tree(String),
}

impl Target {
    /// The location stored in `preferences` as the parts of a URI: a `file`
    /// scheme names a directory, a `content` scheme a document tree, and no
    /// scheme means `default`.
    ///
    /// # Errors
    /// [`Error::Setting`] for a part that is not a string, a scheme of another
    /// kind, or a `file` URI that names no directory.
    pub fn from_preferences(preferences: &Preferences, default: &Path) -> Result<Self, Error> {
        let Some(scheme) = part(preferences, SCHEME)? else {
            return Ok(Self::Directory(default.to_owned()));
        };
        let mut uri = format!("{scheme}:");
        if let Some(authority) = part(preferences, AUTHORITY)? {
            uri.push_str("//");
            uri.push_str(authority);
        }
        uri.push_str(part(preferences, PATH)?.unwrap_or_default());
        if let Some(query) = part(preferences, QUERY)? {
            uri.push('?');
            uri.push_str(query);
        }
        if let Some(fragment) = part(preferences, FRAGMENT)? {
            uri.push('#');
            uri.push_str(fragment);
        }
        match scheme {
            "file" => Url::parse(&uri)
                .ok()
                .and_then(|url| url.to_file_path().ok())
                .map(Self::Directory)
                .ok_or(Error::Setting(PATH)),
            "content" => Ok(Self::Tree(uri)),
            _ => Err(Error::Setting(SCHEME)),
        }
    }
}

impl Target {
    /// Removes the stored location, which is the default directory.
    pub fn reset(preferences: &mut Preferences) {
        for key in [SCHEME, AUTHORITY, PATH, QUERY, FRAGMENT] {
            preferences.remove(key);
        }
    }

    /// Stores the location in `preferences` as the parts of a URI.
    pub fn store(&self, preferences: &mut Preferences) {
        Self::reset(preferences);
        let uri = match self {
            Self::Directory(path) => Url::from_file_path(path).ok(),
            Self::Tree(uri) => Url::parse(uri).ok(),
        };
        let Some(uri) = uri else { return };
        let mut set = |key: &str, value: Option<&str>| {
            if let Some(value) = value {
                preferences.set(key.to_owned(), Value::String(value.to_owned()));
            }
        };
        set(SCHEME, Some(uri.scheme()));
        set(
            AUTHORITY,
            Some(uri.host_str().unwrap_or_default()).filter(|host| !host.is_empty()),
        );
        set(PATH, Some(uri.path()));
        set(QUERY, uri.query());
        set(FRAGMENT, uri.fragment());
    }
}

/// How the platform grants a download location.
pub trait Locations: Send + Sync {
    /// Takes a persistable grant on the document tree `tree`, proves its root
    /// accepts files and releases the grants of every other tree.
    ///
    /// # Errors
    /// The failure of the step the platform refused.
    fn choose_tree(&self, tree: &str) -> io::Result<Target>;

    /// Proves the directory `path` accepts files, creating it first.
    ///
    /// # Errors
    /// The failure to create it or to write into it.
    fn choose_directory(&self, path: &Path) -> io::Result<Target>;

    /// Releases the grant of every document tree.
    ///
    /// # Errors
    /// The failure to release one.
    fn release_trees(&self) -> io::Result<()>;

    /// The download directories of `target`: a directory is created when it
    /// is missing; a document tree needs the platform's grant, so a platform
    /// without trees refuses it.
    ///
    /// # Errors
    /// Any failure to reach or create the location.
    fn reach(&self, target: &Target) -> io::Result<Arc<dyn Location>> {
        match target {
            Target::Directory(path) => {
                fs::create_dir_all(path)?;
                Ok(Arc::new(HostLocation::new(path)))
            }
            Target::Tree(_) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "document trees exist on Android only",
            )),
        }
    }

    /// The text the document `uri` the user picked is shown as: a path where
    /// the platform has one for it, else its address.
    fn shown_document(&self, uri: &str) -> String {
        uri.to_owned()
    }

    /// The text the location `target` is shown as: a path where the platform
    /// has one for it.
    fn shown(&self, target: &Target) -> String {
        match target {
            Target::Directory(path) => path.display().to_string(),
            Target::Tree(uri) => uri.clone(),
        }
    }
}

/// The download location the running download manager reads; it can be
/// replaced while downloads run, and the next access reaches the new one.
pub struct Moving {
    current: Mutex<Arc<dyn Location>>,
}

impl Moving {
    /// The location `first`.
    #[must_use]
    pub fn new(first: Arc<dyn Location>) -> Self {
        Self {
            current: Mutex::new(first),
        }
    }

    /// Makes `next` the location from now on.
    pub fn move_to(&self, next: Arc<dyn Location>) {
        *self.current.locked() = next;
    }

    fn now(&self) -> Arc<dyn Location> {
        Arc::clone(&self.current.locked())
    }
}

impl Location for Moving {
    fn root(&self) -> io::Result<Option<Arc<dyn ehviewer_spider::Directory>>> {
        self.now().root()
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        self.now().directories()
    }

    fn directory(
        &self,
        dirname: &str,
        create: bool,
    ) -> io::Result<Option<Arc<dyn ehviewer_spider::Directory>>> {
        self.now().directory(dirname, create)
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        self.now().remove(dirname)
    }
}

/// A platform whose locations are plain directories.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileLocations;

impl Locations for FileLocations {
    fn choose_tree(&self, _tree: &str) -> io::Result<Target> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "document trees exist on Android only",
        ))
    }

    fn choose_directory(&self, path: &Path) -> io::Result<Target> {
        fs::create_dir_all(path)?;
        let probe = path.join(".ehviewer-probe");
        fs::write(&probe, [])?;
        fs::remove_file(probe)?;
        Ok(Target::Directory(path.to_owned()))
    }

    fn release_trees(&self) -> io::Result<()> {
        Ok(())
    }
}

fn part<'a>(preferences: &'a Preferences, key: &'static str) -> Result<Option<&'a str>, Error> {
    match preferences.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(Error::Setting(key)),
    }
}

#[cfg(test)]
mod tests;
