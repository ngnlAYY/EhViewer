//! The HTTP proxy of the platform, asked when a connection is made.

use std::fmt;

use url::Url;

/// Names the HTTP proxy of a connection, such as the system's.
///
/// The transport asks as it connects, so an answer that changes applies to the
/// connections made from then on. A pooled connection keeps the route it has.
pub trait ProxySource: fmt::Debug + Send + Sync {
    /// The `http` proxy that carries the connection to `url`, of which only
    /// the scheme, host and port matter; `None` connects directly.
    ///
    /// A call may block the thread for a short platform query.
    fn proxy_for(&self, url: &Url) -> Option<Url>;
}
