//! The directories and device facts the services start from.

use std::path::PathBuf;

use ehviewer_reader::decode::Device;
use ehviewer_storage::writer::Platform;

/// The directories and the device facts the services start from.
#[derive(Clone, Debug)]
pub struct Environment {
    /// The private files directory; the settings live below it.
    pub files: PathBuf,
    /// The directory of the databases.
    pub databases: PathBuf,
    /// The private cache directory.
    pub cache: PathBuf,
    /// The download directory used while no location is set.
    pub downloads: PathBuf,
    /// The Chrome version the `User-Agent` carries.
    pub chrome_version: String,
    /// What the database opens with: journal mode, page size and locale.
    pub database: Platform,
    /// The display and API level the image decoding decides by.
    pub device: Device,
    /// The most bytes the heap may grow to; non-positive when unknown.
    pub app_max_memory: i64,
    /// The device's RAM in bytes; non-positive when unknown.
    pub total_memory: i64,
}
