//! Builders the test files share.

use std::sync::Arc;

use ehviewer_http::{Config, MemoryJar, Transport};
use ehviewer_net::exchange::Plan;
use ehviewer_net::http_defaults::Timeouts;

pub const CHROME: &str = "141.0.7390.122";

/// A `GET` plan for `url`.
pub fn get(url: &str, follow_redirects: bool) -> Plan {
    Plan {
        follow_redirects,
        ..Plan::get(url, Some("https://referer.test/page"))
    }
}

/// Timeouts in milliseconds: request, connect, read.
pub fn timeouts(request: Option<u64>, connect: Option<u64>, read: Option<u64>) -> Timeouts {
    Timeouts {
        request_millis: request,
        connect_millis: connect,
        socket_millis: read,
    }
}

pub fn with_config(config: Config) -> (Transport, Arc<MemoryJar>) {
    let jar = Arc::new(MemoryJar::new());
    let transport = Transport::new(config, jar.clone()).expect("transport");
    (transport, jar)
}

pub fn default_transport() -> (Transport, Arc<MemoryJar>) {
    with_config(Config::new(CHROME))
}
