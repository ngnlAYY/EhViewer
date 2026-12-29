//! The directories and device facts the services start from.

use std::path::PathBuf;

use ehviewer_http::Route;
use ehviewer_reader::decode::Device;
use ehviewer_storage::writer::Platform;

/// The application's package as the platform knows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Package {
    /// The application id.
    pub name: String,
    /// The version name.
    pub version_name: String,
    /// The version code.
    pub version_code: i32,
}

/// The directories and the device facts the services start from.
#[derive(Clone, Debug)]
pub struct Environment {
    /// The private files directory; the settings live below it.
    pub files: PathBuf,
    /// The directory of the databases.
    pub databases: PathBuf,
    /// The private cache directory.
    pub cache: PathBuf,
    /// The application's directory on shared storage, when it is mounted; the
    /// crash reports and the saved pages that failed to parse live below it.
    pub external_files: Option<PathBuf>,
    /// The application's cache directory on shared storage, when there is one.
    pub external_cache: Option<PathBuf>,
    /// The download directory used while no location is set.
    pub downloads: PathBuf,
    /// The Chrome version the `User-Agent` carries.
    pub chrome_version: String,
    /// The hosts whose requests go to another origin; empty in the
    /// application.
    pub routes: Vec<Route>,
    /// What the database opens with: journal mode, page size and locale.
    pub database: Platform,
    /// The display and API level the image decoding decides by.
    pub device: Device,
    /// Whether the device is a low-RAM device.
    pub low_ram: bool,
    /// The most bytes the heap may grow to; non-positive when unknown.
    pub app_max_memory: i64,
    /// The device's RAM in bytes; non-positive when unknown.
    pub total_memory: i64,
    /// The application's package.
    pub package: Package,
    /// The device facts a crash report lists, one `NAME=value` line each.
    pub device_info: String,
}

impl Environment {
    /// The country of the default locale (`CN` for `zh_CN`); empty when the
    /// locale names none.
    #[must_use]
    pub fn country(&self) -> &str {
        self.database.locale.split('_').nth(1).unwrap_or_default()
    }

    /// What the reader's memory limits follow: the heap limit, the RAM and
    /// whether the device is a low-RAM device.
    #[must_use]
    pub const fn memory(&self) -> (i64, i64, bool) {
        (self.app_max_memory, self.total_memory, self.low_ram)
    }
}

#[cfg(test)]
mod tests;
