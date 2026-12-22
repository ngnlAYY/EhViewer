//! Why the application services did not start.

use std::{fmt, io};

use ehviewer_data::settings::WrongType;
use ehviewer_storage::writer::OpenError;

/// A failure while the services start. Texts never carry paths, stored values
/// or cookies.
#[derive(Debug)]
pub enum Error {
    /// No per-user data directory can be named.
    UserData,
    /// The platform's directories or facts could not be read.
    Platform(io::ErrorKind),
    /// A platform call failed.
    PlatformCall {
        /// The step the call served.
        step: &'static str,
        /// What failed: the Java exception's class or the JNI failure, never
        /// a message text.
        cause: String,
    },
    /// A directory or the database file could not be created.
    Directory(io::ErrorKind),
    /// The settings file could not be read.
    Settings(ehviewer_preferences::store::Error),
    /// A stored setting holds a value the services cannot use; the key names it.
    Setting(&'static str),
    /// The HTTP transport could not be built.
    Http(ehviewer_http::Error),
    /// The database could not be opened or migrated.
    Database(OpenError),
    /// The data services could not read their settings.
    Data(ehviewer_data::Error),
    /// The download location cannot be used.
    Location(io::ErrorKind),
    /// A cache directory could not be created.
    Cache(io::ErrorKind),
    /// The download list could not be restored.
    Download(ehviewer_download::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UserData => f.write_str("no per-user data directory"),
            Self::Platform(kind) => write!(f, "platform: {kind}"),
            Self::PlatformCall { step, cause } => write!(f, "platform {step}: {cause}"),
            Self::Directory(kind) => write!(f, "application directory: {kind}"),
            Self::Settings(error) => write!(f, "settings file: {error}"),
            Self::Setting(key) => write!(f, "setting {key} has an unusable value"),
            Self::Http(error) => write!(f, "http: {error}"),
            Self::Database(error) => write!(f, "database: {error}"),
            Self::Data(error) => write!(f, "data: {error}"),
            Self::Location(kind) => write!(f, "download location: {kind}"),
            Self::Cache(kind) => write!(f, "cache directory: {kind}"),
            Self::Download(error) => write!(f, "downloads: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Directory(error.kind())
    }
}

impl From<WrongType> for Error {
    fn from(error: WrongType) -> Self {
        Self::Setting(error.0)
    }
}

impl From<ehviewer_preferences::store::Error> for Error {
    fn from(error: ehviewer_preferences::store::Error) -> Self {
        Self::Settings(error)
    }
}

impl From<ehviewer_http::Error> for Error {
    fn from(error: ehviewer_http::Error) -> Self {
        Self::Http(error)
    }
}

impl From<OpenError> for Error {
    fn from(error: OpenError) -> Self {
        Self::Database(error)
    }
}

impl From<ehviewer_data::Error> for Error {
    fn from(error: ehviewer_data::Error) -> Self {
        Self::Data(error)
    }
}

impl From<ehviewer_download::Error> for Error {
    fn from(error: ehviewer_download::Error) -> Self {
        Self::Download(error)
    }
}
