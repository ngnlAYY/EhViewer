//! The error of the updater.

use std::fmt;
use std::io;

use ehviewer_archive::update_package::UpdatePackageError;
use ehviewer_domain::update_policy;
use ehviewer_http::pace::Stopped;

/// Why an update step produced no result.
///
/// Texts never carry URLs, paths, remote bodies or tokens.
#[derive(Debug)]
pub enum Error {
    /// The transport failed.
    Http(ehviewer_http::Error),
    /// The server answered with a failing status.
    Status(u16),
    /// A response is not what the protocol describes.
    Response(ehviewer_net::Error),
    /// The update policy has no decision: no assets, artifacts or runs.
    Policy(update_policy::Error),
    /// The preferences file could not be read or written.
    Preferences(ehviewer_preferences::store::Error),
    /// A stored setting holds a value of another type; the key names it.
    SettingType(&'static str),
    /// The update package is not a usable ZIP or APK.
    Package(UpdatePackageError),
    /// A file operation failed.
    Io(io::ErrorKind),
    /// A response or the package exceeds its limit.
    TooLarge,
    /// The download holds no bytes.
    Empty,
    /// The response head did not arrive in time.
    ConnectTimeout,
    /// The transfer fell below the configured speed.
    LowSpeed,
    /// The APK declares another application id than the running application.
    WrongPackage,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(error) => error.fmt(f),
            Self::Status(status) => write!(f, "The update server answered {status}"),
            Self::Response(error) => error.fmt(f),
            Self::Policy(error) => error.fmt(f),
            Self::Preferences(error) => error.fmt(f),
            Self::SettingType(key) => write!(f, "setting {key} holds a value of another type"),
            Self::Package(error) => error.fmt(f),
            Self::Io(kind) => write!(f, "Update file failed: {kind}"),
            Self::TooLarge => f.write_str("Update data exceeds its limit"),
            Self::Empty => f.write_str("Empty update download"),
            Self::ConnectTimeout => f.write_str("The update server did not answer in time"),
            Self::LowSpeed => f.write_str("The update download is too slow"),
            Self::WrongPackage => f.write_str("The update is for another application"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Http(error) => Some(error),
            _ => None,
        }
    }
}

impl From<Stopped> for Error {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::ConnectTimeout => Self::ConnectTimeout,
            Stopped::Status(status) => Self::Status(status),
            Stopped::LowSpeed => Self::LowSpeed,
            Stopped::Http(error) => Self::Http(error),
        }
    }
}

impl From<ehviewer_http::Error> for Error {
    fn from(error: ehviewer_http::Error) -> Self {
        Self::Http(error)
    }
}

impl From<ehviewer_net::Error> for Error {
    fn from(error: ehviewer_net::Error) -> Self {
        Self::Response(error)
    }
}

impl From<update_policy::Error> for Error {
    fn from(error: update_policy::Error) -> Self {
        Self::Policy(error)
    }
}

impl From<ehviewer_preferences::store::Error> for Error {
    fn from(error: ehviewer_preferences::store::Error) -> Self {
        Self::Preferences(error)
    }
}

impl From<UpdatePackageError> for Error {
    fn from(error: UpdatePackageError) -> Self {
        Self::Package(error)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

#[cfg(test)]
mod tests;
