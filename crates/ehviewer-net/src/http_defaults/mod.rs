//! The defaults the application's HTTP client gives every exchange:
//! - Request headers: Chrome's `Accept` unless the request has one,
//!   `Accept-Language`, and the Chrome `User-Agent` for the installed
//!   Chrome's major version (the desktop one when "Desktop site" is on).
//! - Timeouts: 10 s for a whole exchange and none for connecting or reading. A
//!   speed-tracked transfer has none at all; its own watchdogs time it out.
//!
//! The transport applies the header edits in the order given, before any
//! header the request itself sets later.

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
/// A speed-tracked transfer's timeouts, which replace the client's.
pub const TRANSFER_TIMEOUTS: Timeouts = Timeouts {
    request_millis: None,
    connect_millis: None,
    socket_millis: None,
};

const ACCEPT_HEADER: &str = "Accept";
const ACCEPT_LANGUAGE_HEADER: &str = "Accept-Language";
const USER_AGENT_HEADER: &str = "User-Agent";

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

/// How a [`HeaderEdit`] changes a request's header list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderOp {
    /// Add the values: after the values the request already has
    /// under the name, or as a new name at the end.
    Append,
    /// Remove the name, then add the values: the name moves to the end.
    Replace,
    /// Set the one value: in place of the values the
    /// request has under the name, or as a new name at the end.
    Set,
}

/// One change to a request's headers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderEdit {
    /// How to apply it.
    pub op: HeaderOp,
    /// The header name.
    pub name: String,
    /// The values; exactly one for [`HeaderOp::Set`].
    pub values: Vec<String>,
}

impl HeaderEdit {
    fn new(op: HeaderOp, name: &str, values: Vec<String>) -> Self {
        Self {
            op,
            name: name.to_owned(),
            values,
        }
    }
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

/// The edits that give a request its default headers, in order, given
/// whether the request has an `Accept` header and its `Accept-Language`
/// values.
///
/// `Accept` is added only when absent. `Accept-Language` is appended when the
/// request has none; otherwise the request's values stay first, the name moves
/// to the end and the default is added only if missing. The `User-Agent` is
/// always set.
#[must_use]
pub fn request_edits(
    chrome_version: &str,
    desktop_site: bool,
    has_accept: bool,
    accept_language: Option<&[String]>,
) -> Vec<HeaderEdit> {
    let mut edits = Vec::with_capacity(3);
    if !has_accept {
        edits.push(HeaderEdit::new(
            HeaderOp::Append,
            ACCEPT_HEADER,
            vec![ACCEPT.to_owned()],
        ));
    }
    edits.push(match accept_language {
        None => HeaderEdit::new(
            HeaderOp::Append,
            ACCEPT_LANGUAGE_HEADER,
            vec![ACCEPT_LANGUAGE.to_owned()],
        ),
        Some(existing) => {
            let mut values = existing.to_vec();
            if !existing.iter().any(|value| value == ACCEPT_LANGUAGE) {
                values.push(ACCEPT_LANGUAGE.to_owned());
            }
            HeaderEdit::new(HeaderOp::Replace, ACCEPT_LANGUAGE_HEADER, values)
        }
    });
    edits.push(HeaderEdit::new(
        HeaderOp::Set,
        USER_AGENT_HEADER,
        vec![user_agent(chrome_version, desktop_site)],
    ));
    edits
}

#[cfg(test)]
mod tests;
