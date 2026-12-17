//! The error of the page parsers.

use std::fmt;

/// Why a response could not be turned into a page.
///
/// The text never carries response data, except a message the server itself
/// shows the user.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// The response is malformed or carries an unexpected shape.
    Failed(String),
    /// The session is absent or expired and the user must sign in.
    NeedLogin,
    /// The response is not the expected page, the signature of an IP ban.
    IpBanned(String),
    /// The account lacks the funds the operation needs.
    InsufficientFunds,
}

impl Error {
    pub(crate) fn failed(message: &str) -> Self {
        Self::Failed(message.to_owned())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(message) | Self::IpBanned(message) => f.write_str(message),
            Self::NeedLogin => f.write_str("sign-in is required"),
            Self::InsufficientFunds => f.write_str("insufficient funds"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn errors_display_their_message() {
        assert_eq!(Error::failed("bad page").to_string(), "bad page");
        assert_eq!(Error::IpBanned("blocked".to_owned()).to_string(), "blocked");
        assert_eq!(Error::NeedLogin.to_string(), "sign-in is required");
        assert_eq!(Error::InsufficientFunds.to_string(), "insufficient funds");
    }
}
