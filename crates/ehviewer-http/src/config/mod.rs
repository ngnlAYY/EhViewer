//! The transport's settings.

use ehviewer_net::http_defaults::{CLIENT_TIMEOUTS, TRANSFER_TIMEOUTS, Timeouts};

/// The most bytes a page read buffers, 512 KiB; a longer body is an error.
pub const BODY_LIMIT: usize = 0x80000;

/// How a [`Transport`](crate::Transport) is built.
///
/// [`Config::new`] holds the application's values; tests replace the timeouts
/// and the limit.
#[derive(Clone, Debug)]
pub struct Config {
    /// The installed Chrome's version, which the `User-Agent` carries.
    pub chrome_version: String,
    /// Whether the "Desktop site" setting is on at the start.
    pub desktop_site: bool,
    /// The timeouts of page reads.
    pub timeouts: Timeouts,
    /// The timeouts of speed-tracked transfers, which replace `timeouts`.
    pub transfer_timeouts: Timeouts,
    /// The most bytes a page read buffers.
    pub body_limit: usize,
    /// DER-encoded root certificates trusted in addition to the platform's
    /// trust store.
    pub extra_roots: Vec<Vec<u8>>,
}

impl Config {
    /// The application's configuration for the installed Chrome's version.
    #[must_use]
    pub fn new(chrome_version: impl Into<String>) -> Self {
        Self {
            chrome_version: chrome_version.into(),
            desktop_site: false,
            timeouts: CLIENT_TIMEOUTS,
            transfer_timeouts: TRANSFER_TIMEOUTS,
            body_limit: BODY_LIMIT,
            extra_roots: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
