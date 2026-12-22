//! Gallery-list state interpretation from URL text.
//!
//! The text is read as an absolute URL on one of the two gallery hosts; its
//! first two path segments and the first value of each relevant query field
//! give the mode, category and toplist classification, the numeric defaults and
//! the advanced-search flags of the list-builder state. Input is never logged
//! or copied into errors.

use ehviewer_domain::gallery_rules::{CATEGORY_UNKNOWN, category_from_alias, invert_category};
use percent_encoding::percent_decode_str;
use url::Url;

use crate::Error;
use crate::gallery::GallerySite;
use crate::gallery::list_url::{ADVANCED_SEARCH_FIELDS, GalleryListMode};

const SEGMENTS: usize = 2;

/// Complete list-builder state described by a gallery URL.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct GalleryListUrlState {
    /// The [`GalleryListMode::code`] of the list mode.
    pub mode: i32,
    /// Previous-page cursor.
    pub previous: Option<String>,
    /// Next-page cursor.
    pub next: Option<String>,
    /// Date or toplist page cursor.
    pub seek: Option<String>,
    /// Parsed range, defaulting to zero.
    pub range: i32,
    /// Category mask, or `-1` when absent/invalid.
    pub category: i32,
    /// Search, uploader, tag, or toplist value.
    pub keyword: Option<String>,
    /// Image-search hash when root `f_shash` is present.
    pub image_hash: Option<String>,
    /// Language index; URL parsing does not infer one and always returns `-1`.
    pub language: i32,
    /// Parsed advanced-search option mask, or `-1` when disabled.
    pub advanced_search: i32,
    /// Parsed minimum rating, or `-1` when disabled/invalid.
    pub minimum_rating: i32,
    /// Parsed minimum page count, or `-1` when disabled/invalid.
    pub page_from: i32,
    /// Parsed maximum page count, or `-1` when disabled/invalid.
    pub page_to: i32,
}

/// Interprets `url` as a gallery-list URL.
///
/// Returns `None` when the text is not an absolute URL, its host is not a
/// gallery host, or the path, toplist or category is unsupported.
///
/// # Errors
///
/// [`Error::Invalid`] for an invalid second-stage percent escape in an
/// uploader or tag value. Error text never includes the path or query value.
pub fn parse(url: &str) -> Result<Option<GalleryListUrlState>, Error> {
    let Ok(url) = Url::parse(url) else {
        return Ok(None);
    };
    let hosts = [GallerySite::Public.host(), GallerySite::ExHentai.host()];
    if !url.host_str().is_some_and(|host| hosts.contains(&host)) {
        return Ok(None);
    }
    let segments: Vec<String> = if url.path() == "/" {
        Vec::new()
    } else {
        url.path_segments()
            .into_iter()
            .flatten()
            .take(SEGMENTS)
            .map(|segment| percent_decode_str(segment).decode_utf8_lossy().into_owned())
            .collect()
    };
    interpret(&segments, |name| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    })
}

/// Interprets the once-decoded path `segments` with the query fields `first`
/// returns the first decoded value of.
fn interpret(
    segments: &[String],
    first: impl Fn(&str) -> Option<String>,
) -> Result<Option<GalleryListUrlState>, Error> {
    let Some(head) = segments.first() else {
        return Ok(Some(root(first)));
    };

    match head.as_str() {
        "uploader" | "tag" => {
            let Some(value) = segments.get(1) else {
                return Ok(None);
            };
            let mut state = state_from_query(&first);
            state.mode = if head == "uploader" {
                GalleryListMode::Uploader.code()
            } else {
                GalleryListMode::Tag.code()
            };
            state.keyword = Some(decode_query_component(value)?);
            Ok(Some(state))
        }
        "toplist.php" => Ok(parse_toplist(&first)),
        category_name => {
            let Some(category) =
                category_from_alias(category_name).filter(|category| *category != CATEGORY_UNKNOWN)
            else {
                return Ok(None);
            };
            let mut state = state_from_query(&first);
            state.category = category;
            Ok(Some(state))
        }
    }
}

/// The list at the root path: an image search when `f_shash` is present, even
/// empty.
pub(crate) fn root(first: impl Fn(&str) -> Option<String>) -> GalleryListUrlState {
    let mut state = state_from_query(&first);
    if let Some(image_hash) = first("f_shash") {
        state.mode = GalleryListMode::ImageSearch.code();
        state.image_hash = Some(image_hash);
    }
    state
}

/// The state with no mode-specific fields: the query's cursors, range,
/// category mask (`f_cats` excludes), search text and, only when `advsearch` is
/// exactly `1`, the advanced-search fields.
fn state_from_query(first: &impl Fn(&str) -> Option<String>) -> GalleryListUrlState {
    let number = |name: &str, default| parse_i32(first(name).as_deref(), default);
    let mut state = GalleryListUrlState {
        mode: GalleryListMode::Normal.code(),
        previous: first("prev"),
        next: first("next"),
        seek: first("seek"),
        range: number("range", 0),
        category: first("f_cats")
            .and_then(|value| value.parse::<i32>().ok())
            .map_or(-1, invert_category),
        keyword: first("f_search"),
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    };
    if first("advsearch").as_deref() == Some("1") {
        state.advanced_search = 0;
        for (mask, name) in ADVANCED_SEARCH_FIELDS {
            if first(name).as_deref() == Some("on") {
                state.advanced_search |= mask;
            }
        }
        state.minimum_rating = number("f_srdd", -1);
        state.page_from = number("f_spf", -1);
        state.page_to = number("f_spt", -1);
    }
    state
}

/// A toplist page, `None` for an unsupported `tl`.
fn parse_toplist(first: &impl Fn(&str) -> Option<String>) -> Option<GalleryListUrlState> {
    let toplist = first("tl")?;
    if !matches!(toplist.as_str(), "11" | "12" | "13" | "15") {
        return None;
    }
    Some(GalleryListUrlState {
        mode: GalleryListMode::Toplist.code(),
        previous: None,
        next: None,
        seek: first("p"),
        range: 0,
        category: -1,
        keyword: Some(toplist),
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    })
}

fn decode_query_component(value: &str) -> Result<String, Error> {
    let mut decoded = String::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        let bytes = value.as_bytes();
        match bytes[index] {
            b'+' => {
                decoded.push(' ');
                index += 1;
            }
            b'%' => {
                let mut stripe = Vec::new();
                while index < value.len() && value.as_bytes()[index] == b'%' {
                    if index + 2 >= value.len() {
                        return invalid_path_value();
                    }
                    let high = hex(value.as_bytes()[index + 1]);
                    let low = hex(value.as_bytes()[index + 2]);
                    let (Some(high), Some(low)) = (high, low) else {
                        return invalid_path_value();
                    };
                    stripe.push((high << 4) | low);
                    index += 3;
                }
                decoded.push_str(&String::from_utf8_lossy(&stripe));
            }
            _ => {
                let Some(character) = value[index..].chars().next() else {
                    return invalid_path_value();
                };
                decoded.push(character);
                index += character.len_utf8();
            }
        }
    }
    Ok(decoded)
}

fn invalid_path_value<T>() -> Result<T, Error> {
    Err(Error::Invalid(
        "invalid encoded gallery-list path value".to_owned(),
    ))
}

const fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn parse_i32(value: Option<&str>, default: i32) -> i32 {
    value
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[cfg(test)]
mod tests;
