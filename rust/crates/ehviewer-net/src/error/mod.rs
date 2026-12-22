//! The error of the parsers and request planners.

use std::fmt;

/// Why a response could not be turned into a result, or a request could not be
/// planned.
///
/// The text never carries response data, except a message or reason the server
/// itself shows the user.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// A catalog or search query completed but matched no galleries.
    NoHits,
    /// The watched-only catalog contains no matching galleries.
    NoWatched,
    /// The account has no configured H@H client for the requested operation.
    NoHathClient,
    /// The account lacks the funds the operation needs.
    InsufficientFunds,
    /// The session is absent or expired and the user must sign in.
    NeedLogin,
    /// The gallery cannot be opened; the value is the server-facing reason.
    GalleryUnavailable(String),
    /// The response is not the expected page, the signature of an IP ban; the
    /// value holds details.
    IpBanned(String),
    /// The response or request is malformed; the value is a diagnostic message.
    Invalid(String),
}

impl Error {
    pub(crate) fn invalid(message: &str) -> Self {
        Self::Invalid(message.to_owned())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHits => f.write_str("no galleries matched"),
            Self::NoWatched => f.write_str("no watched galleries matched"),
            Self::NoHathClient => f.write_str("no H@H client is configured"),
            Self::InsufficientFunds => f.write_str("insufficient funds"),
            Self::NeedLogin => f.write_str("sign-in is required"),
            Self::GalleryUnavailable(reason) => write!(f, "gallery unavailable: {reason}"),
            Self::IpBanned(details) => write!(f, "IP address banned: {details}"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<tl::ParseError> for Error {
    /// The parser refuses only a text longer than its 32-bit offsets reach.
    fn from(_: tl::ParseError) -> Self {
        Self::invalid("response HTML is too long")
    }
}

#[cfg(test)]
mod tests;
