//! The plans of the exchanges `EhEngine` makes outside the gallery API
//! ([ADR 0011]): page reads by URL, the multi-page viewer, the torrent and
//! favorite-note popups, the home, funds, news, forums, profile and settings
//! pages, sign-in, the quota reset, the original-image request and the page
//! read after a comment.
//!
//! Android executes each plan with the client that follows redirects or the
//! one that does not, and fills the sign-in fields marked for the user's name
//! and password, which never reach Rust.
//!
//! [ADR 0011]: ../../../../../../docs/rewrite/adr/0011-rust-decides-http.md

use eh_domain::contracts::{ApiEnvelope, RustError};
use serde::{Deserialize, Serialize};

use crate::gallery::GallerySite;
use crate::gallery::request::{RequestKind, gallery_url};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "exchange";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;

const PUBLIC_ORIGIN: &str = "https://e-hentai.org";
const HOME: &str = "https://e-hentai.org/home.php";
const FUNDS: &str = "https://e-hentai.org/exchange.php?t=gp";
const NEWS: &str = "https://e-hentai.org/news.php";
const FORUMS: &str = "https://forums.e-hentai.org/";
const FORUMS_ORIGIN: &str = "https://forums.e-hentai.org";
const SIGN_IN: &str = "https://forums.e-hentai.org/index.php?act=Login&CODE=01";
const SIGN_IN_REFERER: &str = "https://forums.e-hentai.org/index.php?act=Login&CODE=00";

/// The V1 operations, one per `EhEngine` request.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExchangeKind {
    /// `getOriginalImageUrl`: `url` with the caller's `referer`, without
    /// following redirects.
    OriginalImage,
    /// `getPTokenListFromMpv`: the multi-page viewer.
    MultiPageViewer,
    /// `getTorrentList`: the torrent popup.
    TorrentList,
    /// `home.php`, for the image limits and the torrent key.
    Home,
    /// The GP exchange page, for the funds.
    Funds,
    /// `news.php`.
    News,
    /// The forums index, where the profile URL is.
    Forums,
    /// `getProfile`: the profile page at `url`.
    Profile,
    /// `getUConfig`: the site's `uconfig.php`.
    UserConfig,
    /// `getGalleryPage`: the reader page at `url`.
    GalleryPage,
    /// `getGalleryList`: the list at `url`.
    GalleryList,
    /// `getGalleryDetail`: the detail page at `url`.
    GalleryDetail,
    /// `getPreviewList`: the preview page at `url`.
    Previews,
    /// `getFavorites`: the favorites page at `url`.
    Favorites,
    /// `getFavoriteNote`: the add-favorites popup.
    FavoriteNote,
    /// `signIn`: the forums login form.
    SignIn,
    /// `resetImageLimits`: the quota reset form.
    ResetImageLimits,
    /// `commentGallery`: the page read after posting, at the response's
    /// `location` or else at `url`.
    CommentResult,
}

/// The HTTP method.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST` with a form body.
    Post,
}

/// A form value Android supplies.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Credential {
    /// The user name typed into sign-in.
    Username,
    /// The password typed into sign-in.
    Password,
}

/// One form field, in order.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeField {
    /// The field name.
    pub name: String,
    /// The value, empty when [`Self::credential`] is set.
    pub value: String,
    /// The value Android puts in place of [`Self::value`].
    pub credential: Option<Credential>,
}

impl ExchangeField {
    fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
            credential: None,
        }
    }

    fn with_credential(name: &str, credential: Credential) -> Self {
        Self {
            name: name.to_owned(),
            value: String::new(),
            credential: Some(credential),
        }
    }
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeRequest {
    /// Protocol version.
    pub version: u8,
    /// The operation.
    pub kind: ExchangeKind,
    /// The gallery site setting.
    pub site: GallerySite,
    /// The target, for the kinds that read a given URL; for
    /// `commentResult`, the gallery URL the comment was posted to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// `originalImage`: the caller's `Referer`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referer: Option<String>,
    /// `commentResult`: the comment response's `Location`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The gallery id.
    #[serde(default, skip_serializing_if = "is_default")]
    pub gid: i64,
    /// The gallery token.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub token: String,
}

/// A V1 result: one request to send.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangePlan {
    /// The operation, echoed.
    pub kind: ExchangeKind,
    /// The method.
    pub method: Method,
    /// The URL.
    pub url: String,
    /// The `Referer` header.
    pub referer: Option<String>,
    /// The `Origin` header.
    pub origin: Option<String>,
    /// The form fields of a `POST`, in order.
    pub form: Vec<ExchangeField>,
    /// Whether the client follows redirects.
    pub follow_redirects: bool,
    /// How many times to send it when it fails: 2 for exhentai's
    /// `uconfig.php`, which may redirect on the first visit, and 1 otherwise.
    pub attempts: u8,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    value == &T::default()
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &ExchangeRequest) -> ApiEnvelope<ExchangePlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error("Invalid exchange request".to_owned()),
        ),
    }
}

fn get(kind: ExchangeKind, url: &str, referer: Option<&str>) -> ExchangePlan {
    ExchangePlan {
        kind,
        method: Method::Get,
        url: url.to_owned(),
        referer: referer.map(str::to_owned),
        origin: None,
        form: Vec::new(),
        follow_redirects: true,
        attempts: 1,
    }
}

/// The plan for one request; `None` when it lacks an input its kind needs.
fn plan(request: &ExchangeRequest) -> Option<ExchangePlan> {
    if request.version != API_VERSION {
        return None;
    }
    let kind = request.kind;
    let site = request.site;
    let site_origin = format!("https://{}", site.host());
    let detail = || gallery_url(site, RequestKind::DetailUrl, request.gid, &request.token);
    let url = request.url.as_deref();
    Some(match kind {
        ExchangeKind::OriginalImage => ExchangePlan {
            follow_redirects: false,
            ..get(kind, url?, request.referer.as_deref())
        },
        ExchangeKind::MultiPageViewer => get(
            kind,
            &gallery_url(site, RequestKind::MpvUrl, request.gid, &request.token),
            Some(&site_origin),
        ),
        ExchangeKind::TorrentList => get(
            kind,
            &gallery_url(site, RequestKind::TorrentUrl, request.gid, &request.token),
            Some(&detail()),
        ),
        ExchangeKind::FavoriteNote => get(
            kind,
            &gallery_url(
                site,
                RequestKind::AddFavoritesUrl,
                request.gid,
                &request.token,
            ),
            Some(&detail()),
        ),
        ExchangeKind::Home => get(kind, HOME, None),
        ExchangeKind::Funds => get(kind, FUNDS, None),
        ExchangeKind::News => get(kind, NEWS, Some(PUBLIC_ORIGIN)),
        ExchangeKind::Forums => get(kind, FORUMS, None),
        ExchangeKind::Profile => get(kind, url?, Some(FORUMS)),
        ExchangeKind::UserConfig => ExchangePlan {
            attempts: if site == GallerySite::ExHentai { 2 } else { 1 },
            ..get(kind, &format!("{site_origin}/uconfig.php"), None)
        },
        ExchangeKind::GalleryPage => get(kind, url?, Some(&detail())),
        ExchangeKind::GalleryList
        | ExchangeKind::GalleryDetail
        | ExchangeKind::Previews
        | ExchangeKind::Favorites => get(kind, url?, Some(&site_origin)),
        ExchangeKind::SignIn => ExchangePlan {
            method: Method::Post,
            origin: Some(FORUMS_ORIGIN.to_owned()),
            form: vec![
                ExchangeField::new("referer", SIGN_IN_REFERER),
                ExchangeField::new("b", ""),
                ExchangeField::new("bt", ""),
                ExchangeField::with_credential("UserName", Credential::Username),
                ExchangeField::with_credential("PassWord", Credential::Password),
                ExchangeField::new("CookieDate", "1"),
            ],
            ..get(kind, SIGN_IN, Some(SIGN_IN_REFERER))
        },
        ExchangeKind::ResetImageLimits => ExchangePlan {
            method: Method::Post,
            form: vec![ExchangeField::new("reset_imagelimit", "Reset Quota")],
            ..get(kind, HOME, None)
        },
        ExchangeKind::CommentResult => {
            let url = url?;
            get(kind, request.location.as_deref().unwrap_or(url), Some(url))
        }
    })
}

#[cfg(test)]
mod tests;
