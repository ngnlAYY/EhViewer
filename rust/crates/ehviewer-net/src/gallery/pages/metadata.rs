//! Gallery List metadata API response parsing.

use std::fmt;

use ehviewer_domain::contracts::{GalleryMetadataBatch, GalleryMetadataItem};
use ehviewer_domain::gallery_rules::category_value;
use ehviewer_domain::gallery_versions::{CurrentVersion, VersionAnswers, VersionKey, api_fact};
use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::Error;
use crate::cache_keys::thumb_key;
use crate::gallery::lenient::{LenientF64, LenientI64, lenient_i64};
use crate::text::unescape_site_entities;

const INVALID_RESPONSE: &str = "Gallery metadata response is invalid";

struct MetadataResponse {
    items: Vec<RawMetadataItem>,
}

#[derive(Deserialize)]
#[serde(field_identifier)]
enum ResponseField {
    #[serde(rename = "gmetadata")]
    Items,
    #[serde(other)]
    Ignore,
}

impl<'de> Deserialize<'de> for MetadataResponse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ResponseVisitor;
        impl<'de> Visitor<'de> for ResponseVisitor {
            type Value = MetadataResponse;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a metadata response object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut items = None;
                while let Some(key) = map.next_key::<ResponseField>()? {
                    match key {
                        ResponseField::Items => items = Some(map.next_value()?),
                        ResponseField::Ignore => {
                            let _: IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(MetadataResponse {
                    items: items.ok_or_else(|| de::Error::missing_field("gmetadata"))?,
                })
            }
        }
        deserializer.deserialize_map(ResponseVisitor)
    }
}

struct RawMetadataItem {
    gid: i64,
    title: String,
    title_jpn: String,
    category: String,
    thumb: String,
    uploader: Option<String>,
    posted: i64,
    filecount: i32,
    rating: f32,
    tags: Vec<String>,
    current_gid: Option<Box<RawValue>>,
    current_key: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum ItemField {
    Gid,
    Title,
    TitleJpn,
    Category,
    Thumb,
    Uploader,
    Posted,
    Filecount,
    Rating,
    Tags,
    CurrentGid,
    CurrentKey,
    #[serde(other)]
    Ignore,
}

impl<'de> Deserialize<'de> for RawMetadataItem {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ItemVisitor;
        impl<'de> Visitor<'de> for ItemVisitor {
            type Value = RawMetadataItem;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a metadata item object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut gid = None;
                let mut title = None;
                let mut title_jpn = None;
                let mut category = None;
                let mut thumb = None;
                let mut uploader = None;
                let mut posted = None;
                let mut filecount = None;
                let mut rating = None;
                let mut tags = None;
                let mut current_gid = None;
                let mut current_key = None;
                while let Some(key) = map.next_key::<ItemField>()? {
                    match key {
                        ItemField::Gid => gid = Some(map.next_value()?),
                        ItemField::Title => title = Some(map.next_value()?),
                        ItemField::TitleJpn => title_jpn = Some(map.next_value()?),
                        ItemField::Category => category = Some(map.next_value()?),
                        ItemField::Thumb => thumb = Some(map.next_value()?),
                        ItemField::Uploader => uploader = map.next_value()?,
                        ItemField::Posted => posted = Some(map.next_value::<LenientI64>()?.0),
                        ItemField::Filecount => {
                            let value = map.next_value::<LenientI64>()?.0;
                            let count = i32::try_from(value)
                                .map_err(|_| de::Error::custom("filecount overflow"))?;
                            filecount = Some(count);
                        }
                        ItemField::Rating => {
                            let value = map.next_value::<LenientF64>()?.0;
                            #[allow(
                                clippy::cast_possible_truncation,
                                reason = "API ratings are single-precision values validated for finiteness"
                            )]
                            let narrowed = value as f32;
                            if !narrowed.is_finite() {
                                return Err(de::Error::custom("non-finite rating"));
                            }
                            rating = Some(narrowed);
                        }
                        ItemField::Tags => tags = Some(map.next_value()?),
                        // Kept as text, so that any JSON value passes: what
                        // cannot be read is the record's
                        // [`CurrentVersion::Unreadable`], not a bad item.
                        ItemField::CurrentGid => current_gid = Some(map.next_value()?),
                        ItemField::CurrentKey => current_key = Some(map.next_value()?),
                        ItemField::Ignore => {
                            let _: IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(RawMetadataItem {
                    gid: gid.ok_or_else(|| de::Error::missing_field("gid"))?,
                    title: title.ok_or_else(|| de::Error::missing_field("title"))?,
                    title_jpn: title_jpn.ok_or_else(|| de::Error::missing_field("title_jpn"))?,
                    category: category.ok_or_else(|| de::Error::missing_field("category"))?,
                    thumb: thumb.ok_or_else(|| de::Error::missing_field("thumb"))?,
                    uploader,
                    posted: posted.ok_or_else(|| de::Error::missing_field("posted"))?,
                    filecount: filecount.ok_or_else(|| de::Error::missing_field("filecount"))?,
                    rating: rating.ok_or_else(|| de::Error::missing_field("rating"))?,
                    tags: tags.ok_or_else(|| de::Error::missing_field("tags"))?,
                    current_gid,
                    current_key,
                })
            }
        }
        deserializer.deserialize_map(ItemVisitor)
    }
}

/// Parses and normalizes a complete Gallery List metadata response.
///
/// Unknown fields are ignored, a duplicated field takes its last value, `posted`,
/// `filecount` and `rating` may be quoted, and a null or missing uploader is
/// `None`. Item order and repeated gallery identifiers are kept, and one bad item
/// rejects the whole batch. Titles and uploaders have only the seven entities of
/// `unescape_site_entities` decoded. `current_gid` and `current_key` make up the
/// item's [`CurrentVersion`].
///
/// # Errors
///
/// Returns one fixed [`Error::Other`] for malformed JSON, an invalid root or item
/// shape, integer overflow, or a rating not representable as a finite `f32`.
pub fn parse(input: &str) -> Result<GalleryMetadataBatch, Error> {
    let response =
        serde_json::from_str::<MetadataResponse>(input).map_err(|_| invalid_response())?;
    let mut items = Vec::with_capacity(response.items.len());
    for raw in response.items {
        let current_gid = raw.current_gid.as_deref().map(readable);
        let current_key = raw.current_key.as_deref().map(readable);
        let current = current_version(raw.gid, current_gid.as_ref(), current_key.as_ref());
        items.push(GalleryMetadataItem {
            current,
            gallery_id: raw.gid,
            title: unescape_site_entities(&raw.title).into_owned(),
            title_japanese: unescape_site_entities(&raw.title_jpn).into_owned(),
            category: category_value(&raw.category),
            thumbnail_key: thumb_key(&raw.thumb),
            uploader: raw
                .uploader
                .map(|value| unescape_site_entities(&value).into_owned()),
            posted: raw.posted,
            rating: raw.rating,
            tags: raw.tags,
            page_count: raw.filecount,
        });
    }
    Ok(GalleryMetadataBatch { items })
}

/// Parses a metadata response for what it tells about gallery versions.
///
/// An item needs its identifier only. An item with an `error`, which the site
/// sends for a wrong token, is refused and leaves the others as they are.
///
/// # Errors
///
/// The [`Error::Other`] of [`parse`] for malformed JSON, a root without a
/// `gmetadata` array, or an item without an integer `gid`.
pub fn parse_versions(input: &str) -> Result<VersionAnswers, Error> {
    let response = serde_json::from_str::<Value>(input).map_err(|_| invalid_response())?;
    let items = response
        .get("gmetadata")
        .and_then(Value::as_array)
        .ok_or_else(invalid_response)?;
    let mut answers = VersionAnswers::default();
    for item in items {
        let gallery_id = item
            .get("gid")
            .and_then(Value::as_i64)
            .ok_or_else(invalid_response)?;
        if item.get("error").is_some() {
            answers.refused.push(gallery_id);
            continue;
        }
        let current = current_version(gallery_id, item.get("current_gid"), item.get("current_key"));
        answers.facts.extend(api_fact(gallery_id, &current));
    }
    Ok(answers)
}

/// The value of a member; null, which names no version, for JSON that no
/// [`Value`] holds.
fn readable(raw: &RawValue) -> Value {
    serde_json::from_str(raw.get()).unwrap_or_default()
}

fn current_version(
    gallery_id: i64,
    current_gid: Option<&Value>,
    current_key: Option<&Value>,
) -> CurrentVersion {
    if current_gid.is_none() && current_key.is_none() {
        return CurrentVersion::Absent;
    }
    current_gid
        .and_then(lenient_i64)
        .zip(current_key.and_then(Value::as_str))
        .and_then(|(newest, token)| VersionKey::newer(gallery_id, newest, token))
        .map_or(CurrentVersion::Unreadable, CurrentVersion::Newer)
}

fn invalid_response() -> Error {
    Error::Other(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
