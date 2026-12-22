//! Pure gallery-catalog URL construction.
//!
//! This module owns the remote URL protocol: paths, ordered query parameters,
//! category inversion, and search-prefix rules. No cookies, gallery tokens or
//! response bodies cross this API.

use crate::Error;
use crate::gallery::GallerySite;
use ehviewer_domain::gallery_rules::{CATEGORY_NON_H, invert_category};
use url::Url;

/// The query field of each advanced-search option, by its mask bit.
pub(super) const ADVANCED_SEARCH_FIELDS: [(i32, &str); 5] = [
    (1, "f_sh"),
    (2, "f_sto"),
    (4, "f_sfl"),
    (8, "f_sfu"),
    (16, "f_sft"),
];

/// Catalog URL mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryListMode {
    /// Main gallery catalog.
    Normal,
    /// Galleries from one uploader.
    Uploader,
    /// Galleries carrying one tag.
    Tag,
    /// Site-specific popular catalog.
    WhatsHot,
    /// Reverse image-search form.
    ImageSearch,
    /// Watched-tag subscription catalog.
    Subscription,
    /// Public-site toplist.
    Toplist,
}

impl GalleryListMode {
    /// Every mode, at the position of its code.
    const ALL: [Self; 7] = [
        Self::Normal,
        Self::Uploader,
        Self::Tag,
        Self::WhatsHot,
        Self::ImageSearch,
        Self::Subscription,
        Self::Toplist,
    ];

    /// The number that stands for the mode in saved and passed list states.
    #[must_use]
    pub const fn code(self) -> i32 {
        self as i32
    }

    /// The mode of `code`, `None` outside the list modes.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        usize::try_from(code)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
    }
}

/// Complete state needed to construct one gallery-list URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryListUrlRequest {
    /// Gallery host to query.
    pub site: GallerySite,
    /// Whether the user currently has an authenticated gallery session.
    pub signed_in: bool,
    /// Catalog mode to construct.
    pub mode: GalleryListMode,
    /// Previous-page cursor, omitted when blank.
    pub previous: Option<String>,
    /// Next-page cursor, omitted when blank.
    pub next: Option<String>,
    /// Date/toplist seek cursor, omitted when blank.
    pub seek: Option<String>,
    /// Range value; emitted only when positive.
    pub range: i32,
    /// Category bit mask before remote-protocol inversion.
    pub category: i32,
    /// Search, uploader, tag, or toplist value depending on [`Self::mode`].
    pub keyword: Option<String>,
    /// Reverse image-search hash.
    pub image_hash: Option<String>,
    /// Already selected `language:*` tag, or `None` when no filter is active.
    pub language_tag: Option<String>,
    /// Advanced-search option bit mask.
    pub advanced_search: i32,
    /// Minimum rating filter; emitted only when positive.
    pub minimum_rating: i32,
    /// Minimum page-count filter; emitted only when positive.
    pub page_from: i32,
    /// Maximum page-count filter; emitted only when positive.
    pub page_to: i32,
}

/// One fully encoded request target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryListUrlPlan {
    /// HTTPS URL with the catalog path and ordered query parameters.
    pub url: String,
}

/// Constructs one gallery-list URL without accessing session state.
///
/// # Errors
///
/// Returns [`Error::Invalid`] when a mode requires a missing keyword or
/// image hash. Field values are deliberately excluded from error messages.
pub fn build(request: &GalleryListUrlRequest) -> Result<GalleryListUrlPlan, Error> {
    let url = match request.mode {
        GalleryListMode::Normal | GalleryListMode::Subscription => {
            build_normal_or_subscription(request)
        }
        GalleryListMode::Uploader => build_named_catalog(request, "uploader")?,
        GalleryListMode::Tag => build_named_catalog(request, "tag")?,
        GalleryListMode::WhatsHot => base_url(request.site.host(), &["popular"]),
        GalleryListMode::ImageSearch => build_image_search(request)?,
        GalleryListMode::Toplist => build_toplist(request)?,
    };
    Ok(GalleryListUrlPlan { url: url.into() })
}

fn build_normal_or_subscription(request: &GalleryListUrlRequest) -> Url {
    let path = if request.mode == GalleryListMode::Subscription {
        &["watched"][..]
    } else {
        &[]
    };
    let mut url = base_url(request.site.host(), path);
    let category = if !request.signed_in && request.category <= 0 {
        CATEGORY_NON_H
    } else {
        request.category
    };
    if category > 0 {
        append(&mut url, "f_cats", &invert_category(category).to_string());
    }
    if let Some(query) = prefixed_query(request) {
        append_non_blank(&mut url, "f_search", Some(&query));
    }
    append_navigation(&mut url, request);
    append_advanced_search(&mut url, request);
    url
}

fn build_named_catalog(request: &GalleryListUrlRequest, namespace: &str) -> Result<Url, Error> {
    let keyword = required(
        request.keyword.as_deref(),
        "gallery-list URL keyword is missing",
    )?;
    let mut url = base_url(request.site.host(), &[namespace, keyword]);
    append_navigation(&mut url, request);
    Ok(url)
}

fn build_image_search(request: &GalleryListUrlRequest) -> Result<Url, Error> {
    let image_hash = required(
        request.image_hash.as_deref(),
        "gallery-list image-search hash is missing",
    )?;
    let mut url = base_url(request.site.host(), &[]);
    append(&mut url, "f_shash", image_hash);
    Ok(url)
}

fn build_toplist(request: &GalleryListUrlRequest) -> Result<Url, Error> {
    let toplist = required(
        request.keyword.as_deref(),
        "gallery-list toplist value is missing",
    )?;
    let mut url = base_url(GallerySite::Public.host(), &["toplist.php"]);
    append(&mut url, "tl", toplist);
    append_non_blank(&mut url, "p", request.seek.as_deref());
    Ok(url)
}

fn base_url(host: &str, path: &[&str]) -> Url {
    let mut url = Url::parse(&format!("https://{host}/"))
        .expect("source-controlled gallery hosts must form valid HTTPS URLs");
    if !path.is_empty() {
        let mut segments = url
            .path_segments_mut()
            .expect("an HTTPS gallery URL must support path segments");
        segments.pop_if_empty();
        segments.extend(path.iter().copied());
    }
    url
}

fn prefixed_query(request: &GalleryListUrlRequest) -> Option<String> {
    request.keyword.as_ref().map(|keyword| {
        let has_language_operator =
            keyword.contains("gid:") || keyword.contains("l:") || keyword.contains("language:");
        match request.language_tag.as_deref() {
            Some(tag) if !has_language_operator && !keyword.is_empty() => {
                format!("{tag} {keyword}")
            }
            Some(tag) if !has_language_operator => tag.to_owned(),
            _ => keyword.clone(),
        }
    })
}

fn append_navigation(url: &mut Url, request: &GalleryListUrlRequest) {
    append_non_blank(url, "prev", request.previous.as_deref());
    append_non_blank(url, "next", request.next.as_deref());
    append_non_blank(url, "seek", request.seek.as_deref());
    if request.range > 0 {
        append(url, "range", &request.range.to_string());
    }
}

fn append_advanced_search(url: &mut Url, request: &GalleryListUrlRequest) {
    if request.advanced_search <= 0
        && request.minimum_rating <= 0
        && request.page_from <= 0
        && request.page_to <= 0
    {
        return;
    }
    append(url, "advsearch", "1");
    for (mask, name) in ADVANCED_SEARCH_FIELDS {
        if request.advanced_search & mask != 0 {
            append(url, name, "on");
        }
    }
    if request.minimum_rating > 0 {
        append(url, "f_srdd", &request.minimum_rating.to_string());
    }
    if request.page_from > 0 {
        append(url, "f_spf", &request.page_from.to_string());
    }
    if request.page_to > 0 {
        append(url, "f_spt", &request.page_to.to_string());
    }
}

/// Appends the query field unless its value is blank.
pub(super) fn append_non_blank(url: &mut Url, name: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
        append(url, name, value);
    }
}

/// Appends one query field.
pub(super) fn append(url: &mut Url, name: &str, value: &str) {
    url.query_pairs_mut().append_pair(name, value);
}

fn required<'a>(value: Option<&'a str>, message: &str) -> Result<&'a str, Error> {
    value.ok_or_else(|| Error::Invalid(message.to_owned()))
}

#[cfg(test)]
mod tests;
