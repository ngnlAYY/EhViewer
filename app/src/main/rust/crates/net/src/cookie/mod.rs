//! Ktor 3.5.0's cookie codec from `io.ktor.http`, ported so that Rust makes the
//! cookie decisions [ADR 0011] gives it.
//!
//! The application's Ktor client hands cookies to `WebView`'s `CookieManager`
//! through `HttpCookies`. For each request it parses the `CookieManager`
//! string and renders a `Cookie` header. For each response it splits and
//! parses every `Set-Cookie` header and renders it again for `CookieManager`.
//! These functions keep Ktor's results and the JVM exceptions it throws;
//! `native/parity/ktor-cookies` compares them with the pinned Ktor jars.
//!
//! [ADR 0011]: ../../../../../../../docs/rewrite/adr/0011-rust-decides-http.md

mod base64;
pub mod client;
pub mod codec;
#[cfg(test)]
mod corpus;
pub mod date;
pub mod server;
pub mod store;
#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

/// `io.ktor.http.CookieEncoding`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CookieEncoding {
    /// `RAW`: the value as it is.
    Raw,
    /// `DQUOTES`: double quotes around values that need them.
    Dquotes,
    /// `URI_ENCODING`: percent encoding, the default of `Cookie`.
    UriEncoding,
    /// `BASE64_ENCODING`: Base64 of the UTF-8 bytes.
    Base64Encoding,
}

impl CookieEncoding {
    const ALL: [Self; 4] = [
        Self::Raw,
        Self::Dquotes,
        Self::UriEncoding,
        Self::Base64Encoding,
    ];

    /// The enum constant's name, as `$x-enc` carries it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raw => "RAW",
            Self::Dquotes => "DQUOTES",
            Self::UriEncoding => "URI_ENCODING",
            Self::Base64Encoding => "BASE64_ENCODING",
        }
    }

    /// `CookieEncoding.valueOf(name)`.
    ///
    /// # Errors
    ///
    /// `IllegalArgumentException` for a name that is not a constant.
    pub fn value_of(name: &str) -> Result<Self, CookieError> {
        Self::ALL
            .into_iter()
            .find(|encoding| encoding.name() == name)
            .ok_or_else(|| {
                CookieError::new(
                    CookieErrorKind::IllegalArgument,
                    format!("No enum constant io.ktor.http.CookieEncoding.{name}"),
                )
            })
    }
}

/// `io.ktor.http.Cookie`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cookie {
    /// The name.
    pub name: String,
    /// The decoded value.
    pub value: String,
    /// How the value is encoded when rendered.
    pub encoding: CookieEncoding,
    /// `Max-Age`, clamped to `0..=i32::MAX` when parsed.
    pub max_age: Option<i32>,
    /// `Expires`, when it parsed as a date.
    pub expires: Option<date::GmtDate>,
    /// `Domain`.
    pub domain: Option<String>,
    /// `Path`.
    pub path: Option<String>,
    /// `Secure`.
    pub secure: bool,
    /// `HttpOnly`.
    pub http_only: bool,
    /// Every other attribute in header order; an attribute without `=` has an
    /// empty value.
    pub extensions: Vec<(String, String)>,
}

impl Cookie {
    /// `Cookie(name, value)` with Ktor's defaults (URI encoding, no attributes).
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            encoding: CookieEncoding::UriEncoding,
            max_age: None,
            expires: None,
            domain: None,
            path: None,
            secure: false,
            http_only: false,
            extensions: Vec::new(),
        }
    }
}

/// The JVM exception class Ktor throws.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CookieErrorKind {
    /// `java.lang.IllegalArgumentException`.
    IllegalArgument,
    /// `java.util.NoSuchElementException`.
    NoSuchElement,
    /// `java.lang.NumberFormatException`.
    NumberFormat,
    /// `io.ktor.http.URLDecodeException`.
    UrlDecode,
}

impl CookieErrorKind {
    /// The exception's simple class name.
    #[must_use]
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::IllegalArgument => "IllegalArgumentException",
            Self::NoSuchElement => "NoSuchElementException",
            Self::NumberFormat => "NumberFormatException",
            Self::UrlDecode => "URLDecodeException",
        }
    }
}

/// An exception Ktor throws, by class and message.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CookieError {
    /// The exception class.
    pub kind: CookieErrorKind,
    /// The exception message.
    pub message: String,
}

impl CookieError {
    pub(crate) fn new(kind: CookieErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for CookieError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.kind.class_name(), self.message)
    }
}

impl std::error::Error for CookieError {}
