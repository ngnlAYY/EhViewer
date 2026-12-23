//! The plans of the exchanges the HTTP engine makes outside the gallery API:
//! page reads by URL, the multi-page viewer, the torrent and favorite-note
//! popups, the home, funds, news, forums, profile and settings pages,
//! sign-in, the quota reset, the original-image request and the page read
//! after a comment.
//!
//! The transport executes each [`Plan`] with the client that follows
//! redirects or the one that does not, and fills the sign-in fields marked
//! for the user's name and password, which never enter this module.

use crate::gallery::GallerySite;
use crate::gallery::request::{add_favorites_url, detail_url, mpv_url, torrent_url};

const PUBLIC_ORIGIN: &str = GallerySite::Public.origin();
const HOME: &str = "https://e-hentai.org/home.php";
const FUNDS: &str = "https://e-hentai.org/exchange.php?t=gp";
const NEWS: &str = "https://e-hentai.org/news.php";
const FORUMS: &str = "https://forums.e-hentai.org/";
pub(crate) const FORUMS_ORIGIN: &str = "https://forums.e-hentai.org";
const SIGN_IN: &str = "https://forums.e-hentai.org/index.php?act=Login&CODE=01";
const SIGN_IN_REFERER: &str = "https://forums.e-hentai.org/index.php?act=Login&CODE=00";

/// One exchange, with the inputs its request is built from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Exchange {
    /// The original image at `url`, with the caller's `referer`, without
    /// following redirects.
    OriginalImage {
        /// The image URL.
        url: String,
        /// The caller's `Referer`.
        referer: Option<String>,
    },
    /// The multi-page viewer of a gallery.
    MultiPageViewer {
        /// The gallery id.
        gid: i64,
        /// The gallery token.
        token: String,
    },
    /// The torrent popup of a gallery.
    TorrentList {
        /// The gallery id.
        gid: i64,
        /// The gallery token.
        token: String,
    },
    /// `home.php`, for the image limits and the torrent key.
    Home,
    /// The GP exchange page, for the funds.
    Funds,
    /// `news.php`.
    News,
    /// The forums index, where the profile URL is.
    Forums,
    /// The profile page at `url`.
    Profile {
        /// The profile URL.
        url: String,
    },
    /// The site's `uconfig.php`.
    UserConfig,
    /// The reader page at `url` of a gallery.
    GalleryPage {
        /// The page URL.
        url: String,
        /// The gallery id.
        gid: i64,
        /// The gallery token.
        token: String,
    },
    /// The gallery list at `url`.
    GalleryList {
        /// The list URL.
        url: String,
    },
    /// The detail page at `url`.
    GalleryDetail {
        /// The detail URL.
        url: String,
    },
    /// The preview page at `url`.
    Previews {
        /// The preview page URL.
        url: String,
    },
    /// The favorites page at `url`.
    Favorites {
        /// The favorites URL.
        url: String,
    },
    /// The add-favorites popup of a gallery.
    FavoriteNote {
        /// The gallery id.
        gid: i64,
        /// The gallery token.
        token: String,
    },
    /// The forums login form.
    SignIn,
    /// The quota reset form.
    ResetImageLimits,
    /// The page read after posting a comment, at the response's `location`
    /// or else at the gallery `url` the comment was posted to.
    CommentResult {
        /// The gallery URL the comment was posted to.
        url: String,
        /// The comment response's `Location`.
        location: Option<String>,
    },
}

/// The HTTP method.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST` with a form body.
    Post,
}

/// The value of a form field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FieldValue {
    /// A fixed value.
    Text(String),
    /// The user name typed into sign-in, filled in by the transport.
    Username,
    /// The password typed into sign-in, filled in by the transport.
    Password,
}

/// One form field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Field {
    /// The field name.
    pub name: String,
    /// The field value.
    pub value: FieldValue,
}

impl Field {
    /// A field with a fixed value.
    #[must_use]
    pub fn text(name: &str, value: impl Into<String>) -> Self {
        Self::new(name, FieldValue::Text(value.into()))
    }

    fn new(name: &str, value: FieldValue) -> Self {
        Self {
            name: name.to_owned(),
            value,
        }
    }
}

/// One request to send.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// The method.
    pub method: Method,
    /// The URL.
    pub url: String,
    /// The `Referer` header.
    pub referer: Option<String>,
    /// The `Origin` header.
    pub origin: Option<String>,
    /// The form fields of a `POST`, in order.
    pub form: Vec<Field>,
    /// Whether the client follows redirects.
    pub follow_redirects: bool,
    /// How many times to send it when it fails: 2 for exhentai's
    /// `uconfig.php`, which may redirect on the first visit, and 1 otherwise.
    pub attempts: u8,
    /// The `Accept` header; absent selects the default.
    pub accept: Option<String>,
}

impl Plan {
    /// A `GET` of `url` that follows redirects, with an optional `Referer`.
    #[must_use]
    pub fn get(url: impl Into<String>, referer: Option<&str>) -> Self {
        Self {
            method: Method::Get,
            url: url.into(),
            referer: referer.map(str::to_owned),
            origin: None,
            form: Vec::new(),
            follow_redirects: true,
            attempts: 1,
            accept: None,
        }
    }

    /// A form `POST` of `url` that follows redirects (a `POST` redirect is
    /// returned, not followed).
    #[must_use]
    pub fn post(
        url: impl Into<String>,
        referer: Option<&str>,
        origin: Option<&str>,
        form: Vec<Field>,
    ) -> Self {
        Self {
            method: Method::Post,
            origin: origin.map(str::to_owned),
            form,
            ..Self::get(url, referer)
        }
    }
}

impl Exchange {
    /// The request to send for the exchange on the selected `site`.
    #[must_use]
    pub fn plan(&self, site: GallerySite) -> Plan {
        let site_origin = format!("https://{}", site.host());
        let detail = |gid: i64, token: &str| detail_url(&site_origin, gid, token, 0, false);
        match self {
            Self::OriginalImage { url, referer } => Plan {
                follow_redirects: false,
                ..Plan::get(url.as_str(), referer.as_deref())
            },
            Self::MultiPageViewer { gid, token } => {
                Plan::get(mpv_url(&site_origin, *gid, token), Some(&site_origin))
            }
            Self::TorrentList { gid, token } => Plan::get(
                torrent_url(&site_origin, *gid, token),
                Some(&detail(*gid, token)),
            ),
            Self::FavoriteNote { gid, token } => Plan::get(
                add_favorites_url(&site_origin, *gid, token),
                Some(&detail(*gid, token)),
            ),
            Self::Home => Plan::get(HOME, None),
            Self::Funds => Plan::get(FUNDS, None),
            Self::News => Plan::get(NEWS, Some(PUBLIC_ORIGIN)),
            Self::Forums => Plan::get(FORUMS, None),
            Self::Profile { url } => Plan::get(url.as_str(), Some(FORUMS)),
            Self::UserConfig => Plan {
                attempts: if site == GallerySite::ExHentai { 2 } else { 1 },
                ..Plan::get(site.user_config_url(), None)
            },
            Self::GalleryPage { url, gid, token } => {
                Plan::get(url.as_str(), Some(&detail(*gid, token)))
            }
            Self::GalleryList { url }
            | Self::GalleryDetail { url }
            | Self::Previews { url }
            | Self::Favorites { url } => Plan::get(url.as_str(), Some(&site_origin)),
            Self::SignIn => Plan::post(
                SIGN_IN,
                Some(SIGN_IN_REFERER),
                Some(FORUMS_ORIGIN),
                vec![
                    Field::text("referer", SIGN_IN_REFERER),
                    Field::text("b", ""),
                    Field::text("bt", ""),
                    Field::new("UserName", FieldValue::Username),
                    Field::new("PassWord", FieldValue::Password),
                    Field::text("CookieDate", "1"),
                ],
            ),
            Self::ResetImageLimits => Plan::post(
                HOME,
                None,
                None,
                vec![Field::text("reset_imagelimit", "Reset Quota")],
            ),
            Self::CommentResult { url, location } => {
                Plan::get(location.as_deref().unwrap_or(url), Some(url))
            }
        }
    }
}

#[cfg(test)]
mod tests;
