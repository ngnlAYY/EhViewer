//! The release an update check found.

/// A release or build newer than the installed one, as the update dialog
/// shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    /// The release tag, or the abbreviated commit of a CI build.
    pub version: String,
    /// The release notes, or the commit lines since the installed build.
    pub changelog: String,
    /// The URL of the package to download.
    pub download_link: String,
}
