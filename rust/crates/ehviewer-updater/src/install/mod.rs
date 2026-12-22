//! The install of a downloaded APK, as data the platform executes.
//!
//! The package is handed to the system installer as a `VIEW` intent over a
//! content URI of the application's file provider ([`View`]). From API 26 the
//! user must allow the application to install packages first, on the settings
//! screen [`UnknownSources`] names.

use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};

use ehviewer_archive::update_package;

use crate::Error;

/// The first API level that asks the user before an application installs
/// packages.
pub const FIRST_API_WITH_PERMISSION: u32 = 26;
/// The action of the intent that installs the package.
pub const VIEW_ACTION: &str = "android.intent.action.VIEW";
/// The type of the package the installer opens.
pub const PACKAGE_MIME_TYPE: &str = "application/vnd.android.package-archive";
/// `Intent.FLAG_GRANT_READ_URI_PERMISSION`.
pub const FLAG_GRANT_READ_URI_PERMISSION: u32 = 0x1;
/// `Intent.FLAG_ACTIVITY_NEW_TASK`.
pub const FLAG_ACTIVITY_NEW_TASK: u32 = 0x1000_0000;
/// The action of the settings screen of the applications that may install
/// packages.
pub const UNKNOWN_SOURCES_ACTION: &str = "android.settings.MANAGE_UNKNOWN_APP_SOURCES";

/// The intent that opens the package in the installer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The authority of the file provider: the application id and
    /// `.fileprovider`.
    pub authority: String,
    /// The package file; the provider turns it into a content URI.
    pub file: PathBuf,
}

impl View {
    /// The intent that installs `file` for the application `package`.
    #[must_use]
    pub fn of(package: &str, file: &Path) -> Self {
        Self {
            authority: format!("{package}.fileprovider"),
            file: file.to_owned(),
        }
    }

    /// The action, [`VIEW_ACTION`].
    #[must_use]
    pub const fn action(&self) -> &'static str {
        VIEW_ACTION
    }

    /// The type of the data, [`PACKAGE_MIME_TYPE`].
    #[must_use]
    pub const fn mime_type(&self) -> &'static str {
        PACKAGE_MIME_TYPE
    }

    /// The flags: a new task and read access to the content URI.
    #[must_use]
    pub const fn flags(&self) -> u32 {
        FLAG_ACTIVITY_NEW_TASK | FLAG_GRANT_READ_URI_PERMISSION
    }
}

/// The settings screen where the user allows the application to install
/// packages.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownSources {
    /// The data URI: `package:` and the application id.
    pub data: String,
}

impl UnknownSources {
    /// The screen of the application `package`.
    #[must_use]
    pub fn of(package: &str) -> Self {
        Self {
            data: format!("package:{package}"),
        }
    }

    /// The action, [`UNKNOWN_SOURCES_ACTION`].
    #[must_use]
    pub const fn action(&self) -> &'static str {
        UNKNOWN_SOURCES_ACTION
    }
}

/// Checks that the APK `source` declares the application id `package`.
///
/// # Errors
/// [`Error::Package`] for a file that is not an APK with a readable manifest
/// and [`Error::WrongPackage`] for another application id.
pub(crate) fn ensure_package(source: &mut File, package: &str) -> Result<(), Error> {
    source.seek(SeekFrom::Start(0))?;
    if update_package::package_name(source)? == package {
        Ok(())
    } else {
        Err(Error::WrongPackage)
    }
}

#[cfg(test)]
mod tests;
