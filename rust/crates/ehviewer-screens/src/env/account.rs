//! The session operations, and the [`Failure`] and [`Work`] that the host's
//! operations answer with.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use ehviewer_i18n::{Catalog, Locale, Str};
use ehviewer_screen_rules::image_limits::{Funds, Limits};

/// The work of one host operation, which runs on the host's runtime.
pub type Work<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Why a host operation failed: the text the screen shows the user. A session
/// operation's failure never carries what the user typed.
///
/// The text is a catalog string, shown in the locale of the catalog it is
/// rendered with, or a message the site, the transfer or the storage gave.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Failure {
    #[serde(with = "key_name")]
    key: Option<Str>,
    message: String,
}

/// A catalog key kept by its resource name.
mod key_name {
    use ehviewer_i18n::Str;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[allow(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` functions take the field by reference."
    )]
    pub(super) fn serialize<S: Serializer>(
        key: &Option<Str>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        key.map(Str::name).serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Str>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|name| {
                Str::ALL
                    .into_iter()
                    .find(|key| key.name() == name)
                    .ok_or_else(|| D::Error::custom("unknown catalog key"))
            })
            .transpose()
    }
}

impl Failure {
    /// A failure shown as `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            key: None,
            message: message.into(),
        }
    }

    /// A failure shown as the catalog string `key`.
    #[must_use]
    pub fn keyed(key: Str) -> Self {
        Self {
            key: Some(key),
            message: Catalog::new(Locale::Base).text(key).to_owned(),
        }
    }

    /// A failure shown as the catalog string `key` when there is one, and as
    /// `message` otherwise.
    #[must_use]
    pub fn of(key: Option<Str>, message: impl Into<String>) -> Self {
        key.map_or_else(|| Self::new(message), Self::keyed)
    }

    /// The catalog key of the text, if the text is a catalog string.
    #[must_use]
    pub const fn key(&self) -> Option<Str> {
        self.key
    }

    /// The base locale's text: the catalog string of the key, or the message
    /// given.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The text to show in the locale of `catalog`: the catalog string of the
    /// key, or the message given; a failure without a message shows the
    /// catalog's unknown-error text.
    #[must_use]
    pub fn text(&self, catalog: Catalog) -> String {
        match self.key {
            Some(key) => catalog.text(key).to_owned(),
            None if self.message.is_empty() => catalog.text(Str::ErrorUnknown).to_owned(),
            None => self.message.clone(),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// A sign-in the site's own page is carrying out: the session was cleared and
/// waits for the page's cookies. Completing it consumes it.
pub trait Handoff: Send {
    /// Completes the sign-in with the cookies the page left. `true` when it
    /// committed, `false` when a newer session change superseded it.
    fn complete(self: Box<Self>) -> Work<Result<bool, Failure>>;
}

/// The account's image limits and funds, as the home page reports them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Usage {
    /// The images viewed, the maximum and the cost of a reset.
    pub limits: Limits,
    /// The gallery points and credits.
    pub funds: Funds,
}

/// What the sign-in screens and the account button ask of the session.
pub trait Account: Send + Sync {
    /// Signs in with the typed credentials and completes the session's
    /// sign-in. `true` when it committed, `false` when a newer session change
    /// superseded it.
    fn sign_in(&self, username: String, password: String) -> Work<Result<bool, Failure>>;

    /// Selects anonymous browsing.
    fn enter_guest(&self) -> Work<Result<(), Failure>>;

    /// Clears the previous identity and starts a sign-in through the site's
    /// page.
    fn begin_web_sign_in(&self) -> Work<Result<Box<dyn Handoff>, Failure>>;

    /// Turns the stored "Desktop site" setting off, which the transport reads
    /// at its next request.
    ///
    /// # Errors
    /// [`Failure`] when the setting cannot be stored.
    fn disable_desktop_site(&self) -> Result<(), Failure>;

    /// The address of the signed-in account's avatar, when it has one.
    fn avatar(&self) -> Option<String>;

    /// Reads the account's image limits and funds from the site.
    fn image_limits(&self) -> Work<Result<Usage, Failure>>;

    /// Pays for a reset of the image limits.
    fn reset_image_limits(&self) -> Work<Result<(), Failure>>;
}
