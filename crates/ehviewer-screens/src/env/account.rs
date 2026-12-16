//! The session operations the sign-in screens run.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use ehviewer_domain::screen::image_limits::{Funds, Limits};

/// The work of one session operation, which runs on the host's runtime.
pub type Work<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Why a session operation failed: the text the screen shows the user. It
/// never carries what the user typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Failure(String);

impl Failure {
    /// A failure shown as `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// The text to show.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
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
