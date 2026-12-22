//! The system's HTTP proxy, as the platform's `ProxySelector` names it.
//!
//! The platform keeps the default selector at the proxy of the current
//! network, with its exclusion list, and at its script's answers for a PAC
//! proxy. Each connection asks it. A proxy that wants authentication refuses
//! the connection, since the system setting holds no credentials.

#[cfg(target_os = "android")]
mod system;

use url::Url;

#[cfg(target_os = "android")]
pub use system::SystemProxy;

/// The URI the selector is asked about for a connection to `url`: its scheme,
/// host and port.
#[must_use]
pub fn query(url: &Url) -> String {
    format!("{}/", url.origin().ascii_serialization())
}

/// The proxy to connect through for the selector's first answer: the name of
/// its `Proxy.Type` and the host and port of its address.
///
/// Only an `HTTP` proxy is used; `DIRECT`, `SOCKS` and an address that makes
/// no URL connect directly.
#[must_use]
pub fn http_proxy(kind: &str, host: &str, port: i32) -> Option<Url> {
    if kind != "HTTP" || host.is_empty() {
        return None;
    }
    let port = u16::try_from(port).ok().filter(|port| *port != 0)?;
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    Url::parse(&format!("http://{host}:{port}")).ok()
}

#[cfg(test)]
mod tests;
