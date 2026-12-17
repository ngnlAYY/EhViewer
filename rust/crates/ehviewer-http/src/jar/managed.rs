//! A cookie jar over the platform's cookie manager.

use std::future::Future;

use ehviewer_net::cookie::store::{
    CLEAR_IGNEOUS, CookieWrites, SiteCookies, capture_writes, site_cookies,
};
use url::Url;

use super::CookieJar;
use crate::error::Error;

const E_HENTAI: &str = "https://e-hentai.org";
const EX_HENTAI: &str = "https://exhentai.org";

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

/// The identity cookies of the signed-in account.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct IdentityCookies {
    /// `ipb_member_id` of e-hentai.org.
    pub member_id: Option<String>,
    /// `ipb_pass_hash` of e-hentai.org.
    pub pass_hash: Option<String>,
    /// `igneous` of exhentai.org.
    pub igneous: Option<String>,
}

/// The application's cookies, kept in a [`CookieManager`].
///
/// The rules of [`ehviewer_net::cookie::store`] decide what is read and what
/// is written; this type runs the manager calls. Reads of the site cookies
/// look at `https://e-hentai.org` and `https://exhentai.org`.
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

    /// The user id: `ipb_member_id`.
    #[must_use]
    pub fn user_id(&self) -> Option<String> {
        self.site(E_HENTAI).member_id
    }

    /// The Hath perks: `hath_perks` up to its first `-`.
    #[must_use]
    pub fn hath_perks(&self) -> Option<String> {
        self.site(E_HENTAI).hath_perks
    }

    /// The stored identity cookies.
    #[must_use]
    pub fn identity_cookies(&self) -> IdentityCookies {
        let public = self.site(E_HENTAI);
        IdentityCookies {
            member_id: public.member_id,
            pass_hash: public.pass_hash,
            igneous: self.site(EX_HENTAI).igneous,
        }
    }

    /// A `cf_clearance` cookie is stored for e-hentai.org.
    #[must_use]
    pub fn is_cloudflare_bypassed(&self) -> bool {
        self.site(E_HENTAI).cloudflare_bypassed
    }

    /// Removes `igneous` of exhentai.org.
    pub fn clear_igneous(&self) {
        self.manager.set_cookie(EX_HENTAI, CLEAR_IGNEOUS);
    }

    /// Stores the `Cookie` header a request already carries for `url`.
    ///
    /// # Errors
    /// [`Error::Cookie`] when a cookie does not render, after the cookies
    /// before it are stored.
    pub fn capture_request_cookies(&self, url: &Url, header: &str) -> Result<(), Error> {
        self.write(url, capture_writes(header))
    }

    fn site(&self, url: &str) -> SiteCookies {
        site_cookies(self.manager.cookie(url).as_deref())
    }

    fn write(&self, url: &Url, writes: CookieWrites) -> Result<(), Error> {
        for header in &writes.headers {
            self.manager.set_cookie(url.as_str(), header);
        }
        writes
            .failure
            .map_or(Ok(()), |failure| Err(Error::Cookie(failure)))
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
