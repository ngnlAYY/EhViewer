//! Failure classes shared by the gallery parsers.

use std::fmt;

/// Why a gallery response or request could not be turned into a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A catalog or search query completed but matched no galleries.
    NoHits,
    /// The watched-only catalog contains no matching galleries.
    NoWatched,
    /// The account has no configured H@H client for the requested operation.
    NoHathClient,
    /// The account lacks the funds required by the requested operation.
    InsufficientFunds,
    /// The gallery cannot be opened; the value is the server-facing reason.
    GalleryUnavailable(String),
    /// Requests are blocked for the current IP address; the value holds details.
    IpBanned(String),
    /// The response or request is malformed; the value is a diagnostic message.
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHits => formatter.write_str("no galleries matched"),
            Self::NoWatched => formatter.write_str("no watched galleries matched"),
            Self::NoHathClient => formatter.write_str("no H@H client is configured"),
            Self::InsufficientFunds => formatter.write_str("insufficient funds"),
            Self::GalleryUnavailable(reason) => write!(formatter, "gallery unavailable: {reason}"),
            Self::IpBanned(details) => write!(formatter, "IP address banned: {details}"),
            Self::Invalid(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn display_describes_every_failure_class() {
        let cases = [
            (Error::NoHits, "no galleries matched"),
            (Error::NoWatched, "no watched galleries matched"),
            (Error::NoHathClient, "no H@H client is configured"),
            (Error::InsufficientFunds, "insufficient funds"),
            (
                Error::GalleryUnavailable("gone".into()),
                "gallery unavailable: gone",
            ),
            (
                Error::IpBanned("blocked".into()),
                "IP address banned: blocked",
            ),
            (Error::Invalid("bad".into()), "bad"),
        ];
        for (error, text) in cases {
            assert_eq!(error.to_string(), text);
        }
    }
}
