//! The engine handle and the page read every operation shares.

mod classify;
mod read;

use std::sync::Arc;

use ehviewer_http::{Config, CookieJar, Transport};

pub(crate) use classify::{Rejection, classify, failure_of};
pub(crate) use read::Parsed;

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
            shared: Arc::new(Shared { transport, jar }),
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

    /// Selects the desktop `User-Agent` for the requests that follow.
    pub fn set_desktop_site(&self, desktop_site: bool) {
        self.shared.transport.set_desktop_site(desktop_site);
    }
}

#[cfg(test)]
mod tests;
