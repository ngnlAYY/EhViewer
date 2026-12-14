//! An in-process cookie store.

use std::sync::{Mutex, PoisonError};

use ehviewer_net::cookie::{client, server};
use url::Url;

use super::CookieJar;

#[derive(Debug)]
struct Entry {
    domain: String,
    domain_wide: bool,
    name: String,
    stored: String,
}

impl Entry {
    fn serves(&self, host: &str) -> bool {
        host == self.domain
            || (self.domain_wide
                && host
                    .strip_suffix(self.domain.as_str())
                    .is_some_and(|prefix| prefix.ends_with('.')))
    }
}

/// A [`CookieJar`] that lives in the process.
///
/// A cookie is served to its host, and to the hosts below its `Domain`
/// attribute; paths, `Secure` and expiry dates are not applied. `Max-Age=0`
/// removes the cookie.
#[derive(Debug, Default)]
pub struct MemoryJar {
    entries: Mutex<Vec<Entry>>,
}

impl MemoryJar {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl MemoryJar {
    /// Removes every cookie.
    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

impl CookieJar for MemoryJar {
    fn stored(&self, url: &Url) -> Option<String> {
        let host = url.host_str()?;
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let cookies: Vec<_> = entries
            .iter()
            .filter(|entry| entry.serves(host))
            .map(|entry| entry.stored.as_str())
            .collect();
        (!cookies.is_empty()).then(|| cookies.join("; "))
    }

    fn store(&self, url: &Url, set_cookie: &str) {
        let Some((cookie, stored)) = server::parse_server_set_cookie_header(set_cookie)
            .ok()
            .and_then(|cookie| {
                let stored = client::render_cookie_header(&cookie).ok()?;
                Some((cookie, stored))
            })
        else {
            return;
        };
        let attribute = cookie
            .domain
            .as_deref()
            .map(|domain| domain.trim_start_matches('.').to_ascii_lowercase());
        let domain_wide = attribute.is_some();
        let Some(domain) = attribute.or_else(|| url.host_str().map(str::to_owned)) else {
            return;
        };
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|entry| !(entry.domain == domain && entry.name == cookie.name));
        if cookie.max_age != Some(0) {
            entries.push(Entry {
                domain,
                domain_wide,
                name: cookie.name,
                stored,
            });
        }
    }
}

#[cfg(test)]
mod tests;
