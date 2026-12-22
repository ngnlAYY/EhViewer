//! A response's headers.

use std::borrow::Cow;

use reqwest::header::HeaderMap;

/// A response's headers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Headers(HeaderMap);

impl Headers {
    pub(crate) fn new(map: HeaderMap) -> Self {
        Self(map)
    }

    /// The first value of `name`, compared without regard to case; malformed
    /// UTF-8 becomes U+FFFD.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Cow<'_, str>> {
        self.0
            .get(name)
            .map(|value| String::from_utf8_lossy(value.as_bytes()))
    }
}

#[cfg(test)]
mod tests;
