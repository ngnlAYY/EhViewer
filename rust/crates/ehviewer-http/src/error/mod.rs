//! The transport's error.

use std::{fmt, io};

use crate::response::Response;

/// Why an exchange produced no response, or a response the engine's
/// decisions reject.
///
/// Texts never carry request or response data.
#[derive(Debug)]
pub enum Error {
    /// The HTTP client could not be built.
    Client(String),
    /// A URL is not an absolute `http` or `https` URL.
    InvalidUrl,
    /// A header name or value cannot be sent.
    InvalidHeader,
    /// The plan has sign-in fields and no [`Credentials`](crate::Credentials).
    MissingCredentials,
    /// A request, transfer, connect or read timeout ran out.
    Timeout,
    /// A server's certificate was refused, so nothing was sent to that server.
    Certificate,
    /// The connection could not be made.
    Connect(String),
    /// The request failed after it was sent, or the body could not be read.
    Transfer(String),
    /// The server redirected more than 20 times.
    TooManyRedirects,
    /// The body is longer than the configured limit.
    BodyTooLarge {
        /// The limit, in bytes.
        limit: usize,
    },
    /// The response is, or redirects to, the forums' login bounce: the user is
    /// signed out.
    NotLoggedIn,
    /// The original-image `Location` is the login bounce: the funds do not
    /// cover the image.
    InsufficientGp,
    /// The original-image response has no `Location`; the response is the
    /// evidence for the caller's session-failure classification.
    MissingLocation(Box<Response>),
    /// A `Set-Cookie` header could not be parsed, so none of the response's
    /// cookies is stored; or a cookie could not be rendered, so only those
    /// before it are.
    Cookie(ehviewer_net::cookie::CookieError),
}

impl Error {
    pub(crate) fn from_reqwest(error: reqwest::Error) -> Self {
        let error = error.without_url();
        if error.is_timeout() {
            Self::Timeout
        } else if refuses_certificate(&error) {
            Self::Certificate
        } else if error.is_connect() {
            Self::Connect(error.to_string())
        } else {
            Self::Transfer(error.to_string())
        }
    }
}

/// Whether a cause of `error` is rustls refusing the peer's certificate.
fn refuses_certificate(error: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(error);
    while let Some(cause) = current {
        if let Some(tls) = cause.downcast_ref::<rustls::Error>() {
            return matches!(tls, rustls::Error::InvalidCertificate(_));
        }
        // An I/O error's `source` skips the error it wraps.
        current = match cause
            .downcast_ref::<io::Error>()
            .and_then(io::Error::get_ref)
        {
            Some(wrapped) => Some(wrapped),
            None => cause.source(),
        };
    }
    false
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Client(message) => write!(f, "HTTP client: {message}"),
            Self::InvalidUrl => f.write_str("invalid URL"),
            Self::InvalidHeader => f.write_str("invalid header"),
            Self::MissingCredentials => f.write_str("the form needs credentials"),
            Self::Timeout => f.write_str("timeout"),
            Self::Certificate => f.write_str("the server's certificate was refused"),
            Self::Connect(message) => write!(f, "connect: {message}"),
            Self::Transfer(message) => write!(f, "transfer: {message}"),
            Self::TooManyRedirects => f.write_str("too many redirects"),
            Self::BodyTooLarge { limit } => write!(f, "response body exceeds {limit} bytes"),
            Self::NotLoggedIn => f.write_str("sign-in is required"),
            Self::InsufficientGp => f.write_str("insufficient GP"),
            Self::MissingLocation(_) => f.write_str("the response has no Location"),
            // The error's message quotes the header, so only its class shows.
            Self::Cookie(error) => write!(f, "cookie: {}", error.kind.class_name()),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
