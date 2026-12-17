//! The credentials a request carries: the sign-in fields of a plan's form and
//! the bearer token of an API.

use std::fmt;

/// A user name and a password, or a bearer token.
///
/// The values never appear in `Debug` output and cannot be read back; the
/// transport copies them into the form body or the `Authorization` header
/// only. The header goes to the plan's host: a redirect to another host
/// drops it.
pub struct Credentials {
    username: String,
    password: String,
    bearer: Option<String>,
}

impl Credentials {
    /// The credentials of one sign-in.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            bearer: None,
        }
    }

    /// A bearer token for the `Authorization` header; the form fields it
    /// fills are empty.
    #[must_use]
    pub fn bearer(token: impl Into<String>) -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            bearer: Some(token.into()),
        }
    }

    pub(crate) fn username(&self) -> &str {
        &self.username
    }

    pub(crate) fn password(&self) -> &str {
        &self.password
    }

    pub(crate) fn bearer_token(&self) -> Option<&str> {
        self.bearer.as_deref()
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .field("bearer", &self.bearer.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

#[cfg(test)]
mod tests;
