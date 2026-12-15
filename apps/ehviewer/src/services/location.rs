//! The download location the settings name.

use ehviewer_domain::settings::catalog;
use std::path::{Path, PathBuf};

use ehviewer_preferences::preferences::{Preferences, Value};
use url::Url;

use super::Error;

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

fn part<'a>(preferences: &'a Preferences, key: &'static str) -> Result<Option<&'a str>, Error> {
    match preferences.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(Error::Setting(key)),
    }
}

#[cfg(test)]
mod tests;
