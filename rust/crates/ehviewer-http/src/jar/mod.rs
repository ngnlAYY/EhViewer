//! The cookie store the transport reads and writes.

mod managed;
mod memory;

use ehviewer_net::cookie::store::{request_header, response_writes};
pub use managed::{CookieManager, IdentityCookies, ManagedJar};
pub use memory::MemoryJar;
use url::Url;

use crate::error::Error;

/// A cookie store keyed by request URL.
///
/// The application's store is the platform's cookie manager; an adapter
/// implements this trait over it. Its methods may be called from any thread.
pub trait CookieJar: Send + Sync {
    /// The stored cookies for `url` as a cookie string
    /// (`name=value; name=value`), or `None` when there are none.
    fn stored(&self, url: &Url) -> Option<String>;

    /// Stores one `Set-Cookie` header for `url`.
    fn store(&self, url: &Url, set_cookie: &str);

    /// The `Cookie` header of a request to `url`: every stored cookie, and
    /// `nw=1` on e-hentai.org. `None` sends no header.
    fn request_header(&self, url: &Url) -> Option<String> {
        request_header(
            url.host_str().unwrap_or_default(),
            self.stored(url).as_deref(),
        )
    }

    /// Stores the `Set-Cookie` headers of a response to a request for `url`.
    ///
    /// # Errors
    /// [`Error::Cookie`] when a header does not parse, before any is stored,
    /// or does not render, after the cookies before it are stored.
    fn save_response(&self, url: &Url, set_cookie: &[String]) -> Result<(), Error> {
        let writes = response_writes(set_cookie);
        for header in &writes.headers {
            self.store(url, header);
        }
        writes
            .failure
            .map_or(Ok(()), |failure| Err(Error::Cookie(failure)))
    }
}

#[cfg(test)]
mod tests;
