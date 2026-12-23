//! The error of the parsers and request planners: the site's business failures.
//!
//! A message never carries response data, except a message or reason the server
//! itself shows the user.

pub use ehviewer_domain::session::Failure as Error;

/// A response or request that is malformed, with its diagnostic `message`.
pub(crate) fn invalid(message: &str) -> Error {
    Error::Other(message.to_owned())
}
