//! Comment/API request shapes and complete gallery/navigation URL construction.
//!
//! The caller attaches credentials and performs HTTP; plans never contain
//! `apiuid`/`apikey` values or cookies.

use crate::exchange::{Field, Plan};
use crate::gallery::GallerySite;
use ehviewer_domain::text_spans::is_text_whitespace;
use serde_json::{Value, json};
use std::fmt::Write as _;

const WIKI_PREFIX: &str = "https://ehwiki.org/wiki/";

/// Ordered gallery identity in one metadata batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestIdentity {
    /// Signed identifier, retained unchanged.
    pub gid: i64,
    /// Opaque public gallery token; not an API key or cookie.
    pub token: String,
}

/// One API request with exactly the data it needs.
#[derive(Debug, Clone, PartialEq)]
pub enum GalleryRequest {
    /// Reader page API.
    ShowPage {
        /// Gallery identifier.
        gid: i64,
        /// Page token.
        token: String,
        /// Zero-based page number.
        index: i32,
        /// Reader show key; `None` is sent as JSON null.
        show_key: Option<String>,
        /// Previous page token, used as referer only for positive indices.
        previous_token: Option<String>,
    },
    /// Gallery rating API.
    Rate {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
        /// Single-precision submitted rating.
        rating: f32,
    },
    /// Gallery metadata API for a source-ordered batch.
    Metadata {
        /// Galleries to describe.
        identities: Vec<RequestIdentity>,
        /// Optional referer URL.
        referer: Option<String>,
    },
    /// Comment voting API.
    VoteComment {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
        /// Voted comment identifier.
        comment_id: i64,
        /// Submitted vote, unchanged.
        vote: i32,
    },
    /// Tag voting API.
    VoteTag {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
        /// Exact submitted tag string.
        tags: String,
        /// Submitted vote, unchanged.
        vote: i32,
    },
    /// Resolve a gallery token from a page token.
    Token {
        /// Gallery identifier.
        gid: i64,
        /// Page token.
        token: String,
        /// Zero-based page number.
        index: i32,
    },
}

/// Navigation URL to build, with exactly the data each needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Navigation {
    /// Gallery Detail navigation URL.
    Detail {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
        /// Detail list index; non-zero adds `p`.
        index: i32,
        /// Whether the page shows all comments.
        all_comments: bool,
    },
    /// Reader page navigation URL.
    Page {
        /// Gallery identifier.
        gid: i64,
        /// Page token.
        token: String,
        /// Zero-based page number.
        index: i32,
        /// Optional original-image reload parameter; blank values are omitted.
        nl: Option<String>,
    },
    /// Multi-page-viewer navigation URL.
    Mpv {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
    },
    /// Add-favorites popup URL.
    AddFavorites {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
    },
    /// Torrent-list URL.
    Torrent {
        /// Gallery identifier.
        gid: i64,
        /// Gallery token.
        token: String,
    },
    /// Tracker announce URL.
    Tracker {
        /// Gallery identifier.
        gid: i64,
        /// Optional path key; `None` and an empty key are distinct.
        key: Option<String>,
    },
    /// Wiki tag definition; only ASCII spaces become underscores.
    TagDefinition {
        /// Tag text.
        tag: String,
    },
}

/// Complete credential-free API plan.
#[derive(Debug, PartialEq)]
pub struct GalleryRequestPlan {
    /// API endpoint.
    pub url: String,
    /// Optional Referer.
    pub referer: Option<String>,
    /// Origin header.
    pub origin: String,
    /// The members of the JSON object, in the order they are written, without
    /// API credentials.
    pub body: Vec<(&'static str, Value)>,
    /// Whether the caller inserts `apiuid`/`apikey` immediately after the method.
    pub credentials: bool,
}

/// The form `POST` that posts a comment on the gallery at `url`, which is also
/// the referer; a `comment_id` of `None` or `-1` creates a comment, any other
/// edits it.
#[must_use]
pub fn comment_post(site: GallerySite, url: &str, comment: &str, comment_id: Option<i64>) -> Plan {
    let form = match comment_id.filter(|id| *id != -1) {
        None => vec![Field::text("commenttext_new", comment)],
        Some(id) => vec![
            Field::text("commenttext_edit", comment),
            Field::text("edit_comment", id.to_string()),
        ],
    };
    let origin = format!("https://{}", site.host());
    Plan::post(url, Some(url), Some(&origin), form)
}

/// Builds one complete immutable API plan for `request` on `site`.
#[must_use]
pub fn build(site: GallerySite, request: &GalleryRequest) -> GalleryRequestPlan {
    let origin = format!("https://{}", site.host());
    let mut plan = GalleryRequestPlan {
        url: match site {
            GallerySite::Public => "https://api.e-hentai.org/api.php",
            GallerySite::ExHentai => "https://s.exhentai.org/api.php",
        }
        .to_owned(),
        referer: Some(origin.clone()),
        origin: origin.clone(),
        body: Vec::new(),
        credentials: false,
    };
    let text = |value: &str| Value::String(value.to_owned());
    match request {
        GalleryRequest::ShowPage {
            gid,
            token,
            index,
            show_key,
            previous_token,
        } => {
            plan.referer = previous_token
                .as_ref()
                .filter(|_| *index > 0)
                .map(|previous| page_url(&origin, *gid, index - 1, previous, None));
            plan.body = vec![
                ("method", text("showpage")),
                ("gid", json!(gid)),
                ("page", json!(index.wrapping_add(1))),
                ("imgkey", text(token)),
                (
                    "showkey",
                    show_key.as_ref().map_or(Value::Null, |key| text(key)),
                ),
            ];
        }
        GalleryRequest::Rate { gid, token, rating } => {
            plan.referer = Some(detail_url(&origin, *gid, token, 0, false));
            plan.credentials = true;
            plan.body = vec![
                ("method", text("rategallery")),
                ("gid", json!(gid)),
                ("token", text(token)),
                ("rating", json!(rating_steps(*rating))),
            ];
        }
        GalleryRequest::Metadata {
            identities,
            referer,
        } => {
            plan.referer.clone_from(referer);
            let rows: Vec<Value> = identities
                .iter()
                .map(|identity| json!([identity.gid, identity.token]))
                .collect();
            plan.body = vec![
                ("method", text("gdata")),
                ("gidlist", Value::Array(rows)),
                ("namespace", json!(1)),
            ];
        }
        GalleryRequest::VoteComment {
            gid,
            token,
            comment_id,
            vote,
        } => {
            plan.credentials = true;
            plan.body = vec![
                ("method", text("votecomment")),
                ("gid", json!(gid)),
                ("token", text(token)),
                ("comment_id", json!(comment_id)),
                ("comment_vote", json!(vote)),
            ];
        }
        GalleryRequest::VoteTag {
            gid,
            token,
            tags,
            vote,
        } => {
            plan.credentials = true;
            plan.body = vec![
                ("method", text("taggallery")),
                ("gid", json!(gid)),
                ("token", text(token)),
                ("tags", text(tags)),
                ("vote", json!(vote)),
            ];
        }
        GalleryRequest::Token { gid, token, index } => {
            plan.body = vec![
                ("method", text("gtoken")),
                ("pagelist", json!([[gid, token, index.wrapping_add(1)]])),
            ];
        }
    }
    plan
}

/// Builds the URL for `navigation` on `site`.
#[must_use]
pub fn navigation_url(site: GallerySite, navigation: &Navigation) -> String {
    let origin = format!("https://{}", site.host());
    match navigation {
        Navigation::Detail {
            gid,
            token,
            index,
            all_comments,
        } => detail_url(&origin, *gid, token, *index, *all_comments),
        Navigation::Page {
            gid,
            token,
            index,
            nl,
        } => page_url(&origin, *gid, *index, token, nl.as_deref()),
        Navigation::AddFavorites { gid, token } => add_favorites_url(&origin, *gid, token),
        Navigation::Torrent { gid, token } => torrent_url(&origin, *gid, token),
        Navigation::Tracker { gid, key } => {
            let mut url = format!("https://ehtracker.org/{gid}/");
            if let Some(key) = key {
                url.push_str(&encode(key, true));
                url.push('/');
            }
            url.push_str("announce");
            url
        }
        Navigation::TagDefinition { tag } => {
            format!("{WIKI_PREFIX}{}", tag.replace(' ', "_"))
        }
        Navigation::Mpv { gid, token } => mpv_url(&origin, *gid, token),
    }
}

/// The add-favorites popup of a gallery.
pub(crate) fn add_favorites_url(origin: &str, gid: i64, token: &str) -> String {
    format!(
        "{origin}/gallerypopups.php?gid={gid}&t={}&act=addfav",
        encode(token, false)
    )
}

/// The torrent popup of a gallery.
pub(crate) fn torrent_url(origin: &str, gid: i64, token: &str) -> String {
    format!(
        "{origin}/gallerytorrents.php?gid={gid}&t={}",
        encode(token, false)
    )
}

/// The multi-page viewer of a gallery.
pub(crate) fn mpv_url(origin: &str, gid: i64, token: &str) -> String {
    format!("{origin}/mpv/{gid}/{}", encode(token, true))
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "float-to-int saturation maps NaN to zero and infinities to the i32 bounds"
)]
fn rating_steps(rating: f32) -> i32 {
    f64::from(rating * 2.0).ceil() as i32
}

/// The detail page of a gallery.
pub(crate) fn detail_url(
    origin: &str,
    gid: i64,
    token: &str,
    index: i32,
    comments: bool,
) -> String {
    let mut result = format!("{origin}/g/{gid}/{}", encode(token, true));
    if index != 0 {
        write!(result, "?p={index}").expect("String write");
    }
    if comments {
        result.push_str(if index == 0 { "?hc=1" } else { "&hc=1" });
    }
    result
}

fn page_url(origin: &str, gid: i64, index: i32, token: &str, nl: Option<&str>) -> String {
    let mut result = format!(
        "{origin}/s/{}/{gid}-{}",
        encode(token, true),
        index.wrapping_add(1)
    );
    if let Some(nl) = nl.filter(|value| !value.chars().all(is_text_whitespace)) {
        result.push_str("?nl=");
        result.push_str(&encode(nl, false));
    }
    result
}

/// Percent-encodes a path segment (`path`) or a query value. Query values turn
/// spaces into `+`; the unreserved sets differ from `form_urlencoded`, which
/// keeps `*` and escapes `~`.
fn encode(value: &str, path: bool) -> String {
    let mut result = String::new();
    for byte in value.bytes() {
        let allowed = byte.is_ascii_alphanumeric()
            || if path {
                b":@!$&'()*+,;=-._~".contains(&byte)
            } else {
                b"-._~".contains(&byte)
            };
        if allowed {
            result.push(char::from(byte));
        } else if !path && byte == b' ' {
            result.push('+');
        } else {
            write!(result, "%{byte:02X}").expect("String write");
        }
    }
    result
}

#[cfg(test)]
mod tests;
