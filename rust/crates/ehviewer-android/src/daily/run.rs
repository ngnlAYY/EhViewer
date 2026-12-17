//! One run of the daily check.

use std::fmt::Display;

use super::notice::Notice;
use super::outcome::Outcome;

/// The platform that reads an event pane and posts its notice.
pub trait Notifier {
    /// The text of a pane as the platform keeps it.
    type Text;
    /// A failed platform call.
    type Error: Display;

    /// Reads the markup of `html` into a notice.
    ///
    /// # Errors
    /// The platform's error.
    fn parse(&self, html: &str) -> Result<Notice<Self::Text>, Self::Error>;

    /// Posts `notice` on its channel.
    ///
    /// # Errors
    /// The platform's error.
    fn post(&self, notice: Notice<Self::Text>) -> Result<(), Self::Error>;
}

/// Runs the check and posts the notice it yields.
///
/// A check that fails, or a pane the platform cannot read, is
/// [`Outcome::Retry`]. A notice that cannot be posted is logged and the run
/// succeeds: the pane is already recorded as seen.
pub async fn run<E: Display, N: Notifier>(
    check: impl AsyncFnOnce() -> Result<Option<String>, E>,
    notifier: &N,
) -> Outcome {
    let html = match check().await {
        Ok(Some(html)) => html,
        Ok(None) => return Outcome::Success,
        Err(error) => {
            log::error!("daily check: {error}");
            return Outcome::Retry;
        }
    };
    let notice = match notifier.parse(&html) {
        Ok(notice) => notice,
        Err(error) => {
            log::error!("daily check notice: {error}");
            return Outcome::Retry;
        }
    };
    if let Err(error) = notifier.post(notice) {
        log::error!("daily check notification: {error}");
    }
    Outcome::Success
}
