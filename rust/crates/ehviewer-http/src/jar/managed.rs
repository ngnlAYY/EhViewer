//! A cookie jar over the platform's cookie manager.

use std::future::Future;

use ehviewer_domain::session::GallerySite;
use ehviewer_net::cookie::store::{SiteCookies, site_cookies};
use url::Url;

use super::CookieJar;

const E_HENTAI: &str = GallerySite::Public.origin();

/// The platform's cookie manager: cookie strings and `Set-Cookie` headers by
/// URL. Its methods may be called from any thread.
pub trait CookieManager: Send + Sync {
    /// The cookie string stored for `url` (`name=value; name=value`), or
    /// `None` when there are none.
    fn cookie(&self, url: &str) -> Option<String>;

    /// Stores one `Set-Cookie` header for `url`.
    fn set_cookie(&self, url: &str, header: &str);

    /// Writes the cookies to persistent storage.
    fn flush(&self);

    /// Removes every cookie. Resolves once the platform reports completion
    /// and the removal is flushed; the removal and the flush finish even when
    /// the caller drops the returned future.
    fn remove_all_cookies(&self) -> impl Future<Output = ()> + Send;
}

/// The application's cookies, kept in a [`CookieManager`].
///
/// The rules of [`ehviewer_net::cookie::store`] decide what is read and what
/// is written; this type runs the manager calls. Reads of the site cookies
/// look at `https://e-hentai.org`.
#[derive(Debug)]
pub struct ManagedJar<M> {
    manager: M,
}

impl<M: CookieManager> ManagedJar<M> {
    /// A jar over `manager`.
    #[must_use]
    pub const fn new(manager: M) -> Self {
        Self { manager }
    }

    /// Removes every cookie and returns once the manager reports completion.
    pub async fn remove_all_cookies(&self) {
        self.manager.remove_all_cookies().await;
    }

    /// Writes the cookies to persistent storage.
    pub fn flush(&self) {
        self.manager.flush();
    }

    /// Both `ipb_member_id` and `ipb_pass_hash` are stored for e-hentai.org.
    #[must_use]
    pub fn has_signed_in(&self) -> bool {
        self.site(E_HENTAI).signed_in
    }

    /// A `cf_clearance` cookie is stored for e-hentai.org.
    #[must_use]
    pub fn is_cloudflare_bypassed(&self) -> bool {
        self.site(E_HENTAI).cloudflare_bypassed
    }

    fn site(&self, url: &str) -> SiteCookies {
        site_cookies(self.manager.cookie(url).as_deref())
    }
}

impl<M: CookieManager> CookieJar for ManagedJar<M> {
    fn stored(&self, url: &Url) -> Option<String> {
        self.manager.cookie(url.as_str())
    }

    fn store(&self, url: &Url, set_cookie: &str) {
        self.manager.set_cookie(url.as_str(), set_cookie);
    }
}

#[cfg(test)]
mod tests;
