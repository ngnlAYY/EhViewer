//! The spider's errors.

use std::fmt;
use std::io;

use ehviewer_domain::session::Failure as SiteFailure;
use ehviewer_engine::Error as EngineError;
use ehviewer_http::Error as HttpError;
use ehviewer_http::pace::Stopped;
use ehviewer_i18n::{Catalog, Locale, Str};

/// The base locale's text of a catalog key.
fn english(key: Str) -> &'static str {
    Catalog::new(Locale::Base).text(key)
}

/// The text a failed page shows, with the catalog key a renderer localizes it
/// by when the text is a catalog string.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageError {
    key: Option<Str>,
    text: String,
}

impl PageError {
    /// A catalog string, shown in the base locale until a renderer localizes it.
    #[must_use]
    pub fn keyed(key: Str) -> Self {
        Self {
            key: Some(key),
            text: english(key).to_owned(),
        }
    }

    /// A text the site, the transfer or the storage gave.
    #[must_use]
    pub fn plain(text: String) -> Self {
        Self { key: None, text }
    }

    /// The catalog key of the text, if the text is a catalog string.
    #[must_use]
    pub const fn key(&self) -> Option<Str> {
        self.key
    }

    /// The text: the base locale's string of the key, or the text given.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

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

impl Fatal {
    /// The catalog key of the text that shows this failure: the quota and the
    /// funds have one; an IP ban shows the site's own message.
    #[must_use]
    pub const fn key(&self) -> Option<Str> {
        match self {
            Self::IpBanned(_) => None,
            Self::InsufficientGp => Some(Str::InsufficientGp),
            Self::QuotaExceeded => Some(Str::Error509),
        }
    }
}

impl fmt::Display for Fatal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IpBanned(message) => f.write_str(message),
            Self::InsufficientGp => f.write_str("Insufficient GP to download original images"),
            Self::QuotaExceeded => f.write_str(english(Str::Error509)),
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

    fn is_timeout(&self) -> bool {
        matches!(
            self,
            Self::Engine(EngineError::Http(HttpError::Timeout))
                | Self::Http(HttpError::Timeout)
                | Self::ConnectTimeout
                | Self::LowSpeed
        )
    }

    /// The catalog key of the text a failed page shows, when it has one.
    fn key(&self) -> Option<Str> {
        if self.is_timeout() {
            return Some(Str::ErrorTimeout);
        }
        match self {
            Self::Quota => Some(Str::Error509),
            Self::Engine(error) => error.key(),
            _ => None,
        }
    }

    /// What a failed page shows.
    pub(crate) fn page_error(&self) -> PageError {
        self.key()
            .map_or_else(|| PageError::plain(self.message()), PageError::keyed)
    }

    /// The message a failed page shows.
    pub(crate) fn message(&self) -> String {
        match self {
            Self::Engine(EngineError::Http(HttpError::Timeout))
            | Self::Http(HttpError::Timeout)
            | Self::ConnectTimeout
            | Self::LowSpeed => english(Str::ErrorTimeout).to_owned(),
            Self::Quota => Fatal::QuotaExceeded.to_string(),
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

impl From<Stopped> for Failure {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::ConnectTimeout => Self::ConnectTimeout,
            Stopped::Status(status) => Self::Status(status),
            Stopped::LowSpeed => Self::LowSpeed,
            Stopped::Http(error) => Self::Http(error),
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
