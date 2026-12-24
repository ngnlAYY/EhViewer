//! The transport's settings.

use std::sync::Arc;
use std::time::Duration;

use ehviewer_net::http_defaults::{CLIENT_TIMEOUTS, Timeouts};

use crate::proxy::ProxySource;
use crate::trust::TrustStore;

/// The most bytes a page read buffers, 512 KiB; a longer body is an error.
pub const BODY_LIMIT: usize = 0x80000;

/// Requests for one host go to another origin.
///
/// The request keeps its URL for cookies, headers and decisions; only the
/// connection goes to `origin`, with the request's path and query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Route {
    /// The host whose requests are routed, such as `e-hentai.org`.
    pub host: String,
    /// The `http` or `https` origin that receives them, such as
    /// `http://127.0.0.1:8080`.
    pub origin: String,
}

/// How a [`Transport`](crate::Transport) is built.
///
/// [`Config::new`] holds the application's values.
#[derive(Clone, Debug)]
pub struct Config {
    /// The installed Chrome's version, which the `User-Agent` carries.
    pub chrome_version: String,
    /// Whether the "Desktop site" setting is on at the start.
    pub desktop_site: bool,
    /// The timeouts of page reads; the connect and read timeouts apply to
    /// transfers too.
    pub timeouts: Timeouts,
    /// The longest each request of a transfer may take, body included.
    pub transfer_timeout: Option<Duration>,
    /// The most bytes a page read buffers.
    pub body_limit: usize,
    /// DER-encoded root certificates the platform verifier trusts in addition
    /// to the platform's trust store. With any, the client is not built on
    /// Android.
    pub extra_roots: Vec<Vec<u8>>,
    /// The hosts whose requests go to another origin.
    pub routes: Vec<Route>,
    /// The proxy of each connection; without a source, reqwest's own choice
    /// from the environment variables applies.
    pub proxy: Option<Arc<dyn ProxySource>>,
    /// The platform's trust store. With one, a chain must also reach one of
    /// its system roots.
    pub trust_store: Option<Arc<dyn TrustStore>>,
}

impl Config {
    /// The application's configuration for the installed Chrome's version.
    #[must_use]
    pub fn new(chrome_version: impl Into<String>) -> Self {
        Self {
            chrome_version: chrome_version.into(),
            desktop_site: false,
            timeouts: CLIENT_TIMEOUTS,
            transfer_timeout: None,
            body_limit: BODY_LIMIT,
            extra_roots: Vec::new(),
            routes: Vec::new(),
            proxy: None,
            trust_store: None,
        }
    }
}

#[cfg(test)]
mod tests;
