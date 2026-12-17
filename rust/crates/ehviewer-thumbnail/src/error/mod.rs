//! Why a request fails, and what a failed request shows.

use std::fmt;
use std::io;

use ehviewer_domain::session::sign_in::refresh_profile_after_avatar_failure;
use ehviewer_reader::decode;

/// Why an image could not be loaded.
#[derive(Debug)]
pub enum Error {
    /// The exchange failed before a response was read.
    Http(ehviewer_http::Error),
    /// The server answered with a status outside 2xx, or the disk cache holds
    /// such an answer.
    Status(u16),
    /// The response has no body.
    Empty,
    /// The body is longer than the limit.
    TooLarge {
        /// The limit, in bytes.
        limit: usize,
    },
    /// The disk cache or a download directory failed.
    Storage(io::Error),
    /// The bytes could not be decoded.
    Decode(decode::Error),
    /// The key of the downloaded thumbnail has no file extension.
    NoExtension,
    /// The task that does the work did not finish.
    Task,
}

impl Error {
    /// The HTTP status of the failure, when the server or the cache answered
    /// with one.
    #[must_use]
    pub fn status(&self) -> Option<i32> {
        match self {
            Self::Status(status) => Some(i32::from(*status)),
            _ => None,
        }
    }

    /// Whether this failure of an avatar refreshes the profile: only a missing
    /// avatar (HTTP 404) does.
    #[must_use]
    pub fn refreshes_profile(&self) -> bool {
        refresh_profile_after_avatar_failure(self.status())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(error) => write!(f, "{error}"),
            Self::Status(status) => write!(f, "HTTP status {status}"),
            Self::Empty => f.write_str("the response has no body"),
            Self::TooLarge { limit } => write!(f, "the response exceeds {limit} bytes"),
            Self::Storage(error) => write!(f, "storage: {error}"),
            Self::Decode(error) => write!(f, "{error}"),
            Self::NoExtension => f.write_str("the thumbnail key has no extension"),
            Self::Task => f.write_str("the task did not finish"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ehviewer_http::Error> for Error {
    fn from(error: ehviewer_http::Error) -> Self {
        Self::Http(error)
    }
}

impl From<decode::Error> for Error {
    fn from(error: decode::Error) -> Self {
        Self::Decode(error)
    }
}

/// The image a renderer shows in place of one that failed to load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorImage {
    /// The "image failed" drawable.
    ImageFailed,
}

/// A request that failed, with the image its target shows.
#[derive(Debug)]
pub struct Failed {
    /// Why the request failed.
    pub error: Error,
    /// What the target shows instead of the image.
    pub image: ErrorImage,
}

impl Failed {
    pub(crate) fn new(error: Error) -> Self {
        Self {
            error,
            image: ErrorImage::ImageFailed,
        }
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for Failed {}

#[cfg(test)]
mod tests;
