//! The defaults the application's HTTP client gives every exchange
//! ([ADR 0011]). `ktor/Common.kt` set them with Ktor's `DefaultRequest`, a
//! `UserAgent` plugin and `HttpTimeout`:
//! - Request headers: Chrome's `Accept` unless the request has one,
//!   `Accept-Language`, and the Chrome `User-Agent` for the installed
//!   `WebView`'s major version (the desktop one when "Desktop site" is on).
//! - The `User-Agent` `WebView` itself sends: always the mobile one, which
//!   Cloudflare accepts.
//! - Timeouts: 10 s for a whole exchange and none for connecting or reading. A
//!   speed-tracked transfer has none at all; its own watchdogs time it out.
//!
//! Android applies the header edits in the order given, in the request
//! pipeline's `Before` phase, where `DefaultRequest` ran.
//!
//! [ADR 0011]: ../../../../../../docs/rewrite/adr/0011-rust-decides-http.md

use eh_domain::contracts::{ApiEnvelope, RustError};
use serde::{Deserialize, Serialize};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "httpDefaults";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;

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

/// Ktor's `HttpTimeoutConfig` values; `None` is `INFINITE_TIMEOUT_MS`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeouts {
    /// `requestTimeoutMillis`: the whole exchange.
    pub request_millis: Option<u64>,
    /// `connectTimeoutMillis`.
    pub connect_millis: Option<u64>,
    /// `socketTimeoutMillis`: the longest wait for data.
    pub socket_millis: Option<u64>,
}

/// How a [`HeaderEdit`] changes Ktor's `HeadersBuilder`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HeaderOp {
    /// `appendAll(name, values)`: after the values the request already has
    /// under the name, or as a new name at the end.
    Append,
    /// `remove(name)`, then `appendAll(name, values)`: the name moves to the
    /// end.
    Replace,
    /// `set(name, value)` with the one value: in place of the values the
    /// request has under the name, or as a new name at the end.
    Set,
}

/// One change to a request's headers.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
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

/// `substringBefore('.')` of the `WebView` package's `versionName`.
#[must_use]
pub fn chrome_major(web_view_version: &str) -> &str {
    web_view_version
        .split('.')
        .next()
        .unwrap_or(web_view_version)
}

/// The Chrome `User-Agent` for the `WebView` version: Android's, or Linux
/// desktop's when the "Desktop site" setting is on.
#[must_use]
pub fn user_agent(web_view_version: &str, desktop_site: bool) -> String {
    let major = chrome_major(web_view_version);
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

/// The edits `DefaultRequest` and then the `UserAgent` plugin made to a
/// request's headers, in order, given whether the request has an `Accept`
/// header and its `Accept-Language` values.
///
/// `DefaultRequest` added `Accept` only when the name was absent and
/// appended `Accept-Language`. When the request had `Accept-Language`, its
/// KTOR-6946 step kept the request's values first, moved the name to the end
/// and added the default only if it was missing. `userAgent()` sets the
/// header.
#[must_use]
pub fn request_edits(
    web_view_version: &str,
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
        vec![user_agent(web_view_version, desktop_site)],
    ));
    edits
}

/// The V1 operations.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HttpDefaultsKind {
    /// [`request_edits`]: needs `webViewVersion`.
    Request,
    /// The `User-Agent` `WebView` sends: needs `webViewVersion`.
    WebView,
    /// [`CLIENT_TIMEOUTS`].
    Client,
    /// [`TRANSFER_TIMEOUTS`].
    Transfer,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpDefaultsRequest {
    /// Protocol version.
    pub version: u8,
    /// The operation.
    pub kind: HttpDefaultsKind,
    /// The `WebView` package's `versionName`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_view_version: Option<String>,
    /// The "Desktop site" setting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desktop_site: bool,
    /// Whether the request has an `Accept` header.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_accept: bool,
    /// The request's `Accept-Language` values, when it has the header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_language: Option<Vec<String>>,
}

/// A V1 result; the fields the operation does not produce are empty.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpDefaultsPlan {
    /// The operation, echoed.
    pub kind: HttpDefaultsKind,
    /// `request`: the header edits, in order.
    pub edits: Vec<HeaderEdit>,
    /// `webView`: the `User-Agent`.
    pub user_agent: Option<String>,
    /// `client` and `transfer`: the timeouts.
    pub timeouts: Option<Timeouts>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &HttpDefaultsRequest) -> ApiEnvelope<HttpDefaultsPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error("Invalid HTTP defaults request".to_owned()),
        ),
    }
}

fn plan(request: &HttpDefaultsRequest) -> Option<HttpDefaultsPlan> {
    if request.version != API_VERSION {
        return None;
    }
    let mut plan = HttpDefaultsPlan {
        kind: request.kind,
        edits: Vec::new(),
        user_agent: None,
        timeouts: None,
    };
    let web_view_version = request.web_view_version.as_deref();
    match request.kind {
        HttpDefaultsKind::Request => {
            plan.edits = request_edits(
                web_view_version?,
                request.desktop_site,
                request.has_accept,
                request.accept_language.as_deref(),
            );
        }
        HttpDefaultsKind::WebView => plan.user_agent = Some(user_agent(web_view_version?, false)),
        HttpDefaultsKind::Client => plan.timeouts = Some(CLIENT_TIMEOUTS),
        HttpDefaultsKind::Transfer => plan.timeouts = Some(TRANSFER_TIMEOUTS),
    }
    Some(plan)
}

#[cfg(test)]
mod tests;
