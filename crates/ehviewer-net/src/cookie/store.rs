//! The application's cookie storage and the cookie steps around the HTTP
//! client's requests and responses.
//!
//! Cookies live in the platform's cookie store. The caller reads the stored
//! cookie string for a URL and passes it here, and writes each header these
//! functions return back to the store for that URL.

use super::{Cookie, CookieEncoding, CookieError, client, codec, server};

/// The `Set-Cookie` header that clears `igneous` for `https://exhentai.org`:
/// the rendering of an empty URI-encoded `igneous` with `Max-Age=0`,
/// `Domain=exhentai.org` and `Path=/`.
pub const CLEAR_IGNEOUS: &str =
    "igneous=; Max-Age=0; Domain=exhentai.org; Path=/; $x-enc=URI_ENCODING";

const E_HENTAI_HOST: &str = "e-hentai.org";
const MEMBER_ID: &str = "ipb_member_id";
const PASS_HASH: &str = "ipb_pass_hash";
const IGNEOUS: &str = "igneous";
const HATH_PERKS: &str = "hath_perks";
const CLOUDFLARE_CLEARANCE: &str = "cf_clearance";
/// See <https://github.com/Ehviewer-Overhauled/Ehviewer/issues/873>.
const UTMP: &str = "__utmp";

/// What the store reads from one site's stored cookie string.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SiteCookies {
    /// Both `ipb_member_id` and `ipb_pass_hash` are present.
    pub signed_in: bool,
    /// `ipb_member_id`, the user id.
    pub member_id: Option<String>,
    /// `ipb_pass_hash`.
    pub pass_hash: Option<String>,
    /// `igneous`.
    pub igneous: Option<String>,
    /// `hath_perks` up to its first `-`.
    pub hath_perks: Option<String>,
    /// `cf_clearance` is present.
    pub cloudflare_bypassed: bool,
}

impl SiteCookies {
    /// Whether the account can read page tokens from the multi-page viewer:
    /// its Hath perks include `q`.
    #[must_use]
    pub fn mpv_available(&self) -> bool {
        self.hath_perks
            .as_deref()
            .is_some_and(|perks| perks.contains('q'))
    }
}

/// The cookie-store writes for one step, in order, and the error raised
/// after them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CookieWrites {
    /// The headers to set for the step's URL.
    pub headers: Vec<String>,
    /// The error, raised once the headers are set.
    pub failure: Option<CookieError>,
}

/// The `Cookie` header for a request to `host`, or `None` to send none.
/// `stored` is the stored cookie string for the request URL.
///
/// Every stored cookie is sent URI-encoded as `name=value` (spaces as `+`,
/// which cannot fail), and a request to e-hentai.org also sends `nw=1`, which
/// skips the content warning.
#[must_use]
pub fn request_header(host: &str, stored: Option<&str>) -> Option<String> {
    let mut cookies = stored.map_or_else(Vec::new, |stored| {
        client::parse_client_cookies_header(stored, true)
    });
    if host == E_HENTAI_HOST {
        cookies.push(("nw".to_owned(), "1".to_owned()));
    }
    (!cookies.is_empty()).then(|| {
        cookies
            .iter()
            .map(|(name, value)| format!("{name}={}", codec::encode_url_parameter(value, true)))
            .collect::<Vec<_>>()
            .join("; ")
    })
}

/// The writes for a response: every `Set-Cookie` header is split and parsed,
/// then each cookie but `__utmp` is rendered for the request URL.
///
/// A parse failure stops the step before any write; a rendering failure stops
/// it after the cookies before it are written.
#[must_use]
pub fn response_writes(set_cookie: &[String]) -> CookieWrites {
    let parsed: Result<Vec<Cookie>, CookieError> = set_cookie
        .iter()
        .flat_map(|header| server::split_set_cookie_header(header))
        .map(server::parse_server_set_cookie_header)
        .collect();
    match parsed {
        Ok(cookies) => store(cookies),
        Err(failure) => CookieWrites {
            headers: Vec::new(),
            failure: Some(failure),
        },
    }
}

/// The writes for a `Cookie` header a request already carries: its cookies
/// are stored as `RAW` cookies before the stored cookies replace the header.
#[must_use]
pub fn capture_writes(header: &str) -> CookieWrites {
    store(
        client::parse_client_cookies_header(header, true)
            .into_iter()
            .map(|(name, value)| Cookie {
                encoding: CookieEncoding::Raw,
                ..Cookie::new(name, value)
            }),
    )
}

/// Renders each cookie for the store, until a rendering fails.
fn store(cookies: impl IntoIterator<Item = Cookie>) -> CookieWrites {
    let mut writes = CookieWrites::default();
    for cookie in cookies.into_iter().filter(|cookie| cookie.name != UTMP) {
        match server::render_set_cookie_header(&cookie) {
            Ok(header) => writes.headers.push(header),
            Err(failure) => {
                writes.failure = Some(failure);
                break;
            }
        }
    }
    writes
}

/// The reads the store makes of one site's stored cookie string, or of none
/// when the store has no cookie for the URL.
#[must_use]
pub fn site_cookies(stored: Option<&str>) -> SiteCookies {
    let cookies = stored.map_or_else(Vec::new, |stored| {
        client::parse_client_cookies_header(stored, true)
    });
    let get = |name: &str| {
        cookies
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    SiteCookies {
        signed_in: get(MEMBER_ID).is_some() && get(PASS_HASH).is_some(),
        member_id: get(MEMBER_ID),
        pass_hash: get(PASS_HASH),
        igneous: get(IGNEOUS),
        hath_perks: get(HATH_PERKS)
            .map(|perks| perks.split('-').next().unwrap_or_default().to_owned()),
        cloudflare_bypassed: get(CLOUDFLARE_CLEARANCE).is_some(),
    }
}

#[cfg(test)]
mod tests;
