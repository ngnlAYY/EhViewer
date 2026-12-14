//! The engine's error.

use std::fmt;

use ehviewer_domain::session::{Failure, GallerySite};

use crate::engine::failure_of;

/// The message of an empty response from `exhentai.org`.
pub const SAD_PANDA: &str = "Sad Panda\n(without panda)";

/// Why an operation produced no result.
///
/// Texts never carry request or response data.
#[derive(Debug)]
pub enum Error {
    /// The request failed before a response was classified: a timeout, a
    /// connection failure, an oversized body, an invalid URL or a cookie
    /// failure.
    Http(ehviewer_http::Error),
    /// A business failure the site reported, such as
    /// [`Failure::NeedLogin`] for the login bounce.
    Failure(Failure),
    /// The funds do not cover the original image.
    InsufficientGp,
    /// Cloudflare answered with its challenge page.
    CloudflareChallenge,
    /// The response is empty: the IP address is banned. The site category
    /// selects the message; [`SAD_PANDA`] is the one of `exhentai.org`.
    EmptyResponse(GallerySite),
    /// The response has a non-2xx status.
    HttpStatus(u16),
    /// The response body could not be parsed and carries no business failure.
    ParseFailure,
}

impl From<ehviewer_http::Error> for Error {
    fn from(error: ehviewer_http::Error) -> Self {
        match error {
            ehviewer_http::Error::NotLoggedIn => Self::Failure(Failure::NeedLogin),
            ehviewer_http::Error::InsufficientGp => Self::InsufficientGp,
            other => Self::Http(other),
        }
    }
}

impl From<ehviewer_net::gallery::Error> for Error {
    fn from(error: ehviewer_net::gallery::Error) -> Self {
        Self::Failure(failure_of(error))
    }
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        Self::Failure(failure)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(error) => error.fmt(f),
            Self::Failure(failure) => failure.fmt(f),
            Self::InsufficientGp => f.write_str("insufficient GP"),
            Self::CloudflareChallenge => f.write_str("Cloudflare challenge"),
            Self::EmptyResponse(GallerySite::ExHentai) => f.write_str(SAD_PANDA),
            Self::EmptyResponse(GallerySite::Public) => f.write_str("empty response"),
            Self::HttpStatus(status) => write!(f, "HTTP status {status}"),
            Self::ParseFailure => f.write_str("the response could not be parsed"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Http(error) => Some(error),
            Self::Failure(failure) => Some(failure),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
