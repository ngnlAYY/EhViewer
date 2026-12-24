//! The engine handle and the page read every operation shares.

mod classify;
mod parse_errors;
mod read;
mod version_sink;

use std::sync::{Arc, Mutex};

use ehviewer_http::{Config, CookieJar, Transport};

pub(crate) use classify::Rejection;
pub use parse_errors::ParseErrorSink;
pub(crate) use read::Parsed;
pub use version_sink::VersionSink;

/// A handle on the site engine; clones share one transport and cookie jar.
///
/// Operations are async methods grouped by area: [`account`](crate::account),
/// [`catalog`](crate::catalog), [`favorites`](crate::favorites),
/// [`feedback`](crate::feedback), [`reader`](crate::reader) and
/// [`transfers`](crate::transfers). Operations that depend on the selected
/// gallery site take it as an argument.
#[derive(Clone)]
pub struct Engine {
    shared: Arc<Shared>,
}

struct Shared {
    transport: Transport,
    jar: Arc<dyn CookieJar>,
    parse_errors: Mutex<Option<Arc<dyn ParseErrorSink>>>,
    versions: Mutex<Option<Arc<dyn VersionSink>>>,
}

impl Engine {
    /// An engine that sends with a transport built from `config`, over the
    /// cookie store `jar`.
    ///
    /// # Errors
    /// The errors of [`Transport::new`].
    pub fn new(config: Config, jar: Arc<dyn CookieJar>) -> Result<Self, ehviewer_http::Error> {
        let transport = Transport::new(config, Arc::clone(&jar))?;
        Ok(Self {
            shared: Arc::new(Shared {
                transport,
                jar,
                parse_errors: Mutex::new(None),
                versions: Mutex::new(None),
            }),
        })
    }

    /// The transport, for the transfers the engine does not run itself, such
    /// as image downloads.
    #[must_use]
    pub fn transport(&self) -> &Transport {
        &self.shared.transport
    }

    /// The cookie store the transport reads and writes.
    #[must_use]
    pub fn jar(&self) -> &Arc<dyn CookieJar> {
        &self.shared.jar
    }

    /// Reads the desktop `User-Agent` choice from `source` for every request
    /// that follows.
    pub fn follow_desktop_site(&self, source: Arc<dyn Fn() -> bool + Send + Sync>) {
        self.shared.transport.follow_desktop_site(source);
    }
}

#[cfg(test)]
mod tests;
