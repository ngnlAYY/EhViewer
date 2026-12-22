//! The defaults the application's HTTP client gives every exchange:
//! - Request headers: Chrome's `Accept` unless the request has one,
//!   `Accept-Language`, and the Chrome `User-Agent` for the installed
//!   Chrome's major version (the desktop one when "Desktop site" is on).
//! - Timeouts: 10 s for a whole exchange and none for connecting or reading. A
//!   speed-tracked transfer has none at all; its own watchdogs time it out.

/// Chrome's `Accept` for a navigation.
pub const ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7";
/// The `Accept-Language` every request carries.
pub const ACCEPT_LANGUAGE: &str = "en-US,en;q=0.9";
/// The client's timeouts.
pub const CLIENT_TIMEOUTS: Timeouts = Timeouts {
    request_millis: Some(10_000),
    connect_millis: None,
    socket_millis: None,
};
/// Timeout values in milliseconds; `None` means no timeout.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Timeouts {
    /// The whole exchange.
    pub request_millis: Option<u64>,
    /// Establishing the connection.
    pub connect_millis: Option<u64>,
    /// The longest wait for data.
    pub socket_millis: Option<u64>,
}

/// The major version: the text of `chrome_version` before its first dot.
#[must_use]
pub fn chrome_major(chrome_version: &str) -> &str {
    chrome_version.split('.').next().unwrap_or(chrome_version)
}

/// The Chrome `User-Agent` for the Chrome version: the mobile one, or Linux
/// desktop's when the "Desktop site" setting is on.
#[must_use]
pub fn user_agent(chrome_version: &str, desktop_site: bool) -> String {
    let major = chrome_major(chrome_version);
    if desktop_site {
        format!(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36"
        )
    } else {
        format!(
            "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Mobile Safari/537.36"
        )
    }
}

#[cfg(test)]
mod tests;
