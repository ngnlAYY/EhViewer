//! The spider's errors.

use std::fmt;
use std::io;

use ehviewer_domain::session::Failure as SiteFailure;
use ehviewer_engine::Error as EngineError;
use ehviewer_http::Error as HttpError;

/// A failure the user must act on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Fatal {
    /// The address is banned; the value is the site's message.
    IpBanned(String),
    /// The funds do not cover original images.
    InsufficientGp,
    /// The image quota is exhausted.
    QuotaExceeded,
}

impl fmt::Display for Fatal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IpBanned(message) => f.write_str(message),
            Self::InsufficientGp => f.write_str("Insufficient GP to download original images"),
            Self::QuotaExceeded => f.write_str("Image quota exhausted"),
        }
    }
}

/// Why a queen call failed.
#[derive(Debug)]
pub enum Error {
    /// The gallery has no usable page count: the metadata file, the preview
    /// page and the declared count all give none, or give more pages than the
    /// reader supports.
    NoPages,
    /// The queen has not resolved its page count yet.
    NotReady,
    /// The page index is outside the gallery.
    PageOutOfRange {
        /// The requested index.
        index: usize,
        /// The number of pages.
        pages: usize,
    },
    /// The queen already holds a download reference.
    DownloadHeld,
    /// A reference was released that the queen does not hold.
    NotHeld,
    /// A storage operation failed.
    Storage(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPages => f.write_str("the gallery has no usable page count"),
            Self::NotReady => f.write_str("the page count is not resolved yet"),
            Self::PageOutOfRange { index, pages } => {
                write!(f, "page {index} is outside the {pages} pages")
            }
            Self::DownloadHeld => f.write_str("the gallery already has a download reference"),
            Self::NotHeld => f.write_str("the reference is not held"),
            Self::Storage(error) => write!(f, "storage: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            _ => None,
        }
    }
}

/// Why one page attempt failed.
#[derive(Debug)]
pub(crate) enum Failure {
    /// A site request failed.
    Engine(EngineError),
    /// A transfer failed.
    Http(HttpError),
    /// The image answered with a failing status.
    Status(u16),
    /// The page is the quota placeholder.
    Quota,
    /// The image does not match the hash its address names.
    Hash {
        expected: String,
        actual: String,
        url: String,
    },
    /// A storage operation failed.
    Storage(io::Error),
    /// The image has nowhere to go.
    NotSaved,
    /// No response head arrived in time.
    ConnectTimeout,
    /// The transfer fell below the speed level.
    LowSpeed,
    /// `ComicInfo.xml` cannot be encoded.
    Xml,
    /// The attempt was cancelled.
    Cancelled,
}

impl Failure {
    /// The failure the user must act on, if it is one.
    pub(crate) fn fatal(&self) -> Option<Fatal> {
        match self {
            Self::Quota => Some(Fatal::QuotaExceeded),
            Self::Engine(error) => match error {
                EngineError::EmptyResponse(_) => Some(Fatal::IpBanned(error.to_string())),
                EngineError::Failure(SiteFailure::IpBanned(details)) => {
                    Some(Fatal::IpBanned(details.clone()))
                }
                EngineError::InsufficientGp => Some(Fatal::InsufficientGp),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a file the transfer needs is missing.
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Storage(error) if error.kind() == io::ErrorKind::NotFound)
    }

    /// The message a failed page shows.
    pub(crate) fn message(&self) -> String {
        match self {
            Self::Quota => Fatal::QuotaExceeded.to_string(),
            Self::Engine(EngineError::Http(HttpError::Timeout))
            | Self::Http(HttpError::Timeout)
            | Self::ConnectTimeout
            | Self::LowSpeed => "Timeout".to_owned(),
            Self::Engine(error) => self
                .fatal()
                .map_or_else(|| error.to_string(), |fatal| fatal.to_string()),
            Self::Http(error) => error.to_string(),
            Self::Status(status) => status_text(*status),
            Self::Hash {
                expected,
                actual,
                url,
            } => format!("File hash mismatch: expected {expected}, but got {actual}\nURL: {url}"),
            Self::Storage(error) => error.to_string(),
            Self::NotSaved => "Check failed.".to_owned(),
            Self::Xml => "invalid ComicInfo XML".to_owned(),
            Self::Cancelled => "Cancelled".to_owned(),
        }
    }
}

fn status_text(status: u16) -> String {
    match http::StatusCode::from_u16(status)
        .ok()
        .and_then(|code| code.canonical_reason())
    {
        Some(reason) => format!("{status} {reason}"),
        None => status.to_string(),
    }
}

#[cfg(test)]
mod tests;
