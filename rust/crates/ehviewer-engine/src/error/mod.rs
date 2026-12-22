//! The engine's error.

use std::fmt;

use ehviewer_domain::session::{Failure, GallerySite};
use ehviewer_i18n::{Catalog, Locale, Str};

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

impl Error {
    /// The catalog key of the text that shows this error, when the catalog
    /// has one: a timeout, insufficient funds for an original image or an
    /// archive, an archive download without an H@H client, a subscription
    /// without watched tags, a page that needs a sign-in, a Cloudflare
    /// challenge, an empty response from the public site (an IP ban) and an
    /// unparsable response (a parse error). The other errors have no catalog
    /// text; their own text is what a screen shows.
    #[must_use]
    pub const fn key(&self) -> Option<Str> {
        match self {
            Self::Http(ehviewer_http::Error::Timeout) => Some(Str::ErrorTimeout),
            Self::InsufficientGp => Some(Str::InsufficientGp),
            Self::Failure(Failure::NoHathClient) => Some(Str::DownloadArchiveFailureNoHath),
            Self::Failure(Failure::InsufficientFunds) => Some(Str::InsufficientFunds),
            Self::Failure(Failure::NoWatched) => Some(Str::GalleryListEmptyHitSubscription),
            Self::Failure(Failure::NeedLogin) => Some(Str::SignInFirst),
            Self::CloudflareChallenge => Some(Str::CloudflareBypassFailed),
            Self::EmptyResponse(GallerySite::Public) => Some(Str::ErrorIpBanned),
            Self::ParseFailure => Some(Str::ErrorParseError),
            _ => None,
        }
    }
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

impl From<ehviewer_net::Error> for Error {
    fn from(error: ehviewer_net::Error) -> Self {
        Self::Failure(failure_of(error))
    }
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        Self::Failure(failure)
    }
}

/// A response status with its standard reason phrase, or the bare number when
/// it has none.
#[must_use]
pub fn status_text(status: u16) -> String {
    match http::StatusCode::from_u16(status)
        .ok()
        .and_then(|code| code.canonical_reason())
    {
        Some(reason) => format!("{status} {reason}"),
        None => status.to_string(),
    }
}

/// The base locale's text of a catalog key.
fn english(key: Str) -> &'static str {
    Catalog::new(Locale::Base).text(key)
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(error) => error.fmt(f),
            // The site's own words are the whole message.
            Self::Failure(Failure::GalleryUnavailable(text) | Failure::IpBanned(text)) => {
                f.write_str(text)
            }
            Self::Failure(failure) => failure.fmt(f),
            Self::InsufficientGp => f.write_str("insufficient GP"),
            Self::CloudflareChallenge => f.write_str("Cloudflare challenge"),
            Self::EmptyResponse(GallerySite::ExHentai) => f.write_str(SAD_PANDA),
            Self::EmptyResponse(GallerySite::Public) => f.write_str(english(Str::ErrorIpBanned)),
            Self::HttpStatus(status) => f.write_str(&status_text(*status)),
            Self::ParseFailure => f.write_str(english(Str::ErrorParseError)),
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
