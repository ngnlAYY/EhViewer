//! The sign-in credentials a plan's form fields are filled from.

use std::fmt;

/// A user name and a password.
///
/// The values never appear in `Debug` output and cannot be read back; the
/// transport copies them into the form body only.
pub struct Credentials {
    username: String,
    password: String,
}

impl Credentials {
    /// The credentials of one sign-in.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
        }
    }

    pub(crate) fn username(&self) -> &str {
        &self.username
    }

    pub(crate) fn password(&self) -> &str {
        &self.password
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .finish()
    }
}

#[cfg(test)]
mod tests;
