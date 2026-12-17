//! The addresses of the application's file provider.
//!
//! A file the application writes for another application to read (a page to
//! share or copy) is handed out as a content address of the provider the
//! manifest declares, never as a `file:` address.

use std::path::PathBuf;

use url::Url;

/// The authority of the application's file provider.
#[must_use]
pub fn authority(package: &str) -> String {
    format!("{package}.fileprovider")
}

/// The file a `file:` address names, or `None` for any other address.
#[must_use]
pub fn file_of(address: &str) -> Option<PathBuf> {
    Url::parse(address)
        .ok()
        .filter(|url| url.scheme() == "file")
        .and_then(|url| url.to_file_path().ok())
}

#[cfg(test)]
mod tests;
