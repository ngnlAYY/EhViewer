//! Gallery List metadata API response parsing.
//!
//! The module takes only the response JSON and emits normalized metadata in
//! source order; request construction, credentials, batching and HTTP stay with
//! the caller.

use std::fmt;

use ehviewer_domain::contracts::{GalleryMetadataBatch, GalleryMetadataItem};
use ehviewer_domain::gallery_rules::category_value;
use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, Visitor};

use crate::Error;
use crate::cache_keys::thumb_key;
use crate::gallery::lenient::{LenientF64, LenientI64};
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
                })
            }
        }
        deserializer.deserialize_map(ItemVisitor)
    }
}

/// Parses and normalizes a complete Gallery List metadata response.
///
/// Unknown fields are ignored,
/// duplicate JSON fields use their final value, API numeric strings are accepted, nullable
/// or missing uploaders become `None`, item order and duplicate gallery identifiers are
/// preserved, and all required fields must decode before any entry is produced.
/// Only the seven entities recognized by `unescape_site_entities` are decoded.
///
/// # Errors
///
/// Returns one fixed [`Error::Invalid`] for malformed JSON, an invalid root or item
/// shape, integer overflow, or a rating not representable as a finite `f32`. Response
/// text and gallery capabilities are never copied into the error.
pub fn parse(input: &str) -> Result<GalleryMetadataBatch, Error> {
    let response =
        serde_json::from_str::<MetadataResponse>(input).map_err(|_| invalid_response())?;
    let mut items = Vec::with_capacity(response.items.len());
    for raw in response.items {
        items.push(GalleryMetadataItem {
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

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
