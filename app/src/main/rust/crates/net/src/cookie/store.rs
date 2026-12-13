//! The application's cookie storage, `EhCookieStore`, with the `HttpCookies`
//! plugin steps around it ([ADR 0011]).
//!
//! Cookies stay in `WebView`'s `CookieManager`. Android reads
//! `CookieManager.getCookie(url)` and passes the string here, and hands each
//! string these functions return to `CookieManager.setCookie(url, header)`.
//!
//! [ADR 0011]: ../../../../../../../docs/rewrite/adr/0011-rust-decides-http.md

use eh_domain::contracts::{ApiEnvelope, RustError};
use serde::{Deserialize, Serialize};

use super::{Cookie, CookieEncoding, CookieError, client, codec, server};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "cookieStore";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;
/// The `Set-Cookie` header `EhCookieStore.clearIgneous` writes for
/// `https://exhentai.org`: Ktor's rendering of an empty URI-encoded `igneous`
/// with `Max-Age=0`, `Domain=exhentai.org` and `Path=/`.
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

/// What `EhCookieStore` reads from one site's `CookieManager` string.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteCookies {
    /// `hasSignedIn`: both `ipb_member_id` and `ipb_pass_hash` are present.
    pub signed_in: bool,
    /// `ipb_member_id`, which `getUserId` returns.
    pub member_id: Option<String>,
    /// `ipb_pass_hash`.
    pub pass_hash: Option<String>,
    /// `igneous`.
    pub igneous: Option<String>,
    /// `getHathPerks`: `hath_perks` up to its first `-`.
    pub hath_perks: Option<String>,
    /// `isCloudflareBypassed`: `cf_clearance` is present.
    pub cloudflare_bypassed: bool,
}

/// The `CookieManager.setCookie` calls for one step, in order, and the
/// exception Ktor throws after them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CookieWrites {
    /// The headers to set for the step's URL.
    pub headers: Vec<String>,
    /// The exception, thrown once the headers are set.
    pub failure: Option<CookieError>,
}

/// `sendCookiesWith` over `EhCookieStore.get`: the `Cookie` header for a
/// request to `host`, or `None` to remove it. `stored` is
/// `CookieManager.getCookie` for the request URL.
///
/// Every stored cookie is a URI-encoded `Cookie(name, value)`, and a request to
/// e-hentai.org also sends `nw=1`, which skips the content warning.
/// `renderCookieHeader` of a URI-encoded cookie is `name=` and
/// `encodeURLParameter(value, spaceToPlus = true)`, which cannot fail.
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

/// `saveCookiesFrom` over `EhCookieStore.addCookie`: every `Set-Cookie` header
/// of a response is split and parsed, then each cookie but `__utmp` is
/// rendered for the request URL.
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

/// `captureHeaderCookies`: a `Cookie` header a request already carries is
/// stored as `RAW` cookies before `sendCookiesWith` replaces it.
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

/// `EhCookieStore.addCookie` for each cookie, until a rendering fails.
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

/// `CookieManager.getCookies` (`parseClientCookiesHeader` of the stored
/// string) and the reads `EhCookieStore` makes of it; `None` when
/// `CookieManager` has no cookie for the URL.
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

/// The V1 operations.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CookieStoreKind {
    /// [`request_header`]: needs `host`; `cookies` is the stored string.
    Request,
    /// [`response_writes`]: needs `headers`.
    Response,
    /// [`capture_writes`]: needs `cookies`, the request's `Cookie` header.
    Capture,
    /// [`site_cookies`]: `cookies` is the stored string.
    Site,
    /// [`CLEAR_IGNEOUS`] as the one write.
    ClearIgneous,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieStoreRequest {
    /// Protocol version.
    pub version: u8,
    /// The operation.
    pub kind: CookieStoreKind,
    /// The request URL's host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// A `CookieManager` string (`None` when it has none for the URL) or, for
    /// `capture`, the request's `Cookie` header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cookies: Option<String>,
    /// A response's `Set-Cookie` headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<Vec<String>>,
}

/// A V1 result; the fields the operation does not produce are empty.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieStorePlan {
    /// The operation, echoed.
    pub kind: CookieStoreKind,
    /// `request`: the `Cookie` header, or `None` to remove it.
    pub header: Option<String>,
    /// `response`, `capture` and `clearIgneous`: the `CookieManager.setCookie`
    /// headers, in order.
    pub writes: Vec<String>,
    /// `response` and `capture`: the exception to throw after the writes.
    pub failure: Option<CookieError>,
    /// `site`: what `EhCookieStore` reads.
    pub site: Option<SiteCookies>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &CookieStoreRequest) -> ApiEnvelope<CookieStorePlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error("Invalid cookie store request".to_owned()),
        ),
    }
}

fn plan(request: &CookieStoreRequest) -> Option<CookieStorePlan> {
    if request.version != API_VERSION {
        return None;
    }
    let mut plan = CookieStorePlan {
        kind: request.kind,
        header: None,
        writes: Vec::new(),
        failure: None,
        site: None,
    };
    let cookies = request.cookies.as_deref();
    let writes = match request.kind {
        CookieStoreKind::Request => {
            plan.header = request_header(request.host.as_deref()?, cookies);
            return Some(plan);
        }
        CookieStoreKind::Site => {
            plan.site = Some(site_cookies(cookies));
            return Some(plan);
        }
        CookieStoreKind::Response => response_writes(request.headers.as_deref()?),
        CookieStoreKind::Capture => capture_writes(cookies?),
        CookieStoreKind::ClearIgneous => CookieWrites {
            headers: vec![CLEAR_IGNEOUS.to_owned()],
            failure: None,
        },
    };
    plan.writes = writes.headers;
    plan.failure = writes.failure;
    Some(plan)
}

#[cfg(test)]
mod tests;
