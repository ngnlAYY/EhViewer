//! The error of the download manager.

use std::fmt;
use std::io;

use ehviewer_domain::download::DownloadQueueError;

use crate::archive;

/// Why a download operation failed.
///
/// Texts never carry stored values; a setting is named by its key.
#[derive(Debug)]
pub enum Error {
    /// The database failed.
    Storage(ehviewer_storage::query::Error),
    /// The queue refused a command.
    Queue(DownloadQueueError),
    /// The spider failed.
    Spider(ehviewer_spider::Error),
    /// The preferences file could not be read.
    Preferences(ehviewer_preferences::store::Error),
    /// A stored setting holds a value of another type or an unknown value.
    Setting(String),
    /// A file operation failed.
    Io(io::Error),
    /// An archive could not be made.
    Archive(archive::Error),
    /// No download label has that name.
    UnknownLabel(String),
    /// The arguments violate a rule of the operation.
    InvalidInput,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(f, "database: {error}"),
            Self::Queue(error) => write!(f, "queue: {error}"),
            Self::Spider(error) => write!(f, "spider: {error}"),
            Self::Preferences(error) => write!(f, "settings file: {error}"),
            Self::Setting(key) => write!(f, "setting {key} has an unusable value"),
            Self::Io(error) => write!(f, "files: {error}"),
            Self::Archive(error) => write!(f, "archive: {error}"),
            Self::UnknownLabel(_) => f.write_str("no such download label"),
            Self::InvalidInput => f.write_str("the arguments are not valid"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            Self::Queue(error) => Some(error),
            Self::Spider(error) => Some(error),
            Self::Preferences(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::Archive(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ehviewer_storage::query::Error> for Error {
    fn from(error: ehviewer_storage::query::Error) -> Self {
        Self::Storage(error)
    }
}

impl From<DownloadQueueError> for Error {
    fn from(error: DownloadQueueError) -> Self {
        Self::Queue(error)
    }
}

impl From<ehviewer_spider::Error> for Error {
    fn from(error: ehviewer_spider::Error) -> Self {
        Self::Spider(error)
    }
}

impl From<ehviewer_preferences::store::Error> for Error {
    fn from(error: ehviewer_preferences::store::Error) -> Self {
        Self::Preferences(error)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<archive::Error> for Error {
    fn from(error: archive::Error) -> Self {
        Self::Archive(error)
    }
}

impl From<ehviewer_domain::InvalidInput> for Error {
    fn from(_: ehviewer_domain::InvalidInput) -> Self {
        Self::InvalidInput
    }
}

#[cfg(test)]
mod tests;
