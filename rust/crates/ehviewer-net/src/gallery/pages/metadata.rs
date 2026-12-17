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

use crate::gallery::Error;
use crate::text::unescape_site_entities;

const INVALID_RESPONSE: &str = "Gallery metadata response is invalid";
const EHGT_THUMBNAIL_PREFIX: &str = "https://ehgt.org/";
const EX_V1_THUMBNAIL_PREFIX: &str = "https://s.exhentai.org/t/";
const EX_THUMBNAIL_PREFIX: &str = "https://s.exhentai.org/";

struct MetadataResponse {
    items: Vec<RawMetadataItem>,
}

enum ResponseField {
    Items,
    Ignore,
}

impl<'de> Deserialize<'de> for ResponseField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldVisitor;
        impl Visitor<'_> for FieldVisitor {
            type Value = ResponseField;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a metadata response field")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(if value == "gmetadata" {
                    ResponseField::Items
                } else {
                    ResponseField::Ignore
                })
            }
        }
        deserializer.deserialize_identifier(FieldVisitor)
    }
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

struct LenientI64(i64);

impl<'de> Deserialize<'de> for LenientI64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct I64Visitor;
        impl Visitor<'_> for I64Visitor {
            type Value = LenientI64;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an integer or numeric string")
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(LenientI64(value))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                i64::try_from(value)
                    .map(LenientI64)
                    .map_err(|_| E::custom("integer overflow"))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                value
                    .parse::<i64>()
                    .map(LenientI64)
                    .map_err(|_| E::custom("invalid integer string"))
            }
        }
        deserializer.deserialize_any(I64Visitor)
    }
}

struct LenientF64(f64);

impl<'de> Deserialize<'de> for LenientF64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F64Visitor;
        impl Visitor<'_> for F64Visitor {
            type Value = LenientF64;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a number or numeric string")
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "API ratings are small decimal numbers"
                )]
                Ok(LenientF64(value as f64))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "API ratings are small decimal numbers"
                )]
                Ok(LenientF64(value as f64))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                Ok(LenientF64(value))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                value
                    .parse::<f64>()
                    .map(LenientF64)
                    .map_err(|_| E::custom("invalid float string"))
            }
        }
        deserializer.deserialize_any(F64Visitor)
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
    Ignore,
}

impl<'de> Deserialize<'de> for ItemField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldVisitor;
        impl Visitor<'_> for FieldVisitor {
            type Value = ItemField;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a metadata item field")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(match value {
                    "gid" => ItemField::Gid,
                    "title" => ItemField::Title,
                    "title_jpn" => ItemField::TitleJpn,
                    "category" => ItemField::Category,
                    "thumb" => ItemField::Thumb,
                    "uploader" => ItemField::Uploader,
                    "posted" => ItemField::Posted,
                    "filecount" => ItemField::Filecount,
                    "rating" => ItemField::Rating,
                    "tags" => ItemField::Tags,
                    _ => ItemField::Ignore,
                })
            }
        }
        deserializer.deserialize_identifier(FieldVisitor)
    }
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
            thumbnail_key: metadata_thumbnail_key(&raw.thumb),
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

fn metadata_thumbnail_key(url: &str) -> String {
    let key = url.strip_prefix(EHGT_THUMBNAIL_PREFIX).unwrap_or(url);
    let key = key.strip_prefix(EX_V1_THUMBNAIL_PREFIX).unwrap_or(key);
    key.strip_prefix(EX_THUMBNAIL_PREFIX)
        .unwrap_or(key)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use crate::gallery::Error;
    use ehviewer_domain::contracts::{GalleryMetadataBatch, GalleryMetadataItem};

    use super::{INVALID_RESPONSE, parse};
    use crate::text::unescape_site_entities;

    const RESPONSE: &str = include_str!("../../../test_data/gallery_metadata.json");
    #[test]
    fn parses_and_normalizes_the_offline_fixture() {
        let batch = parse(RESPONSE).expect("checked-in gallery metadata should parse");
        assert_eq!(batch.items.len(), 2);
        assert_eq!(
            batch.items[0],
            GalleryMetadataItem {
                gallery_id: 101,
                title: "Rock & Roll &unknown; &lt;".to_owned(),
                title_japanese: "日本 <特集> \"一\"".to_owned(),
                category: 0x8,
                thumbnail_key: "ab/c.jpg".to_owned(),
                uploader: Some("Alice 'A' × &mystery;".to_owned()),
                posted: 1_700_000_000,
                rating: 4.75,
                tags: vec!["language:english".to_owned(), "artist:sample".to_owned()],
                page_count: 12,
            }
        );
        let second = &batch.items[1];
        assert_eq!(second.gallery_id, -7);
        assert_eq!(second.category, 0x800);
        assert_eq!(second.thumbnail_key, "key.jpg");
        assert_eq!(second.uploader, None);
        assert_eq!(second.rating.to_bits(), (-0.0_f32).to_bits());
        assert_eq!(second.page_count, i32::MIN);
    }

    #[test]
    fn accepts_empty_batches_unknown_fields_and_preserves_item_order_and_duplicates() {
        assert_eq!(
            parse(r#"{"gmetadata":[],"ignored":true}"#)
                .expect("empty metadata should remain a success"),
            GalleryMetadataBatch { items: Vec::new() }
        );
        let input = format!(
            r#"{{"gmetadata":[{},{}]}}"#,
            raw_item(9, "first", "misc", "first.jpg", "null", "0", 1),
            raw_item(9, "second", "MISC", "second.jpg", "null", "5", 2),
        );
        let batch = parse(&input).expect("duplicates should remain source ordered");
        assert_eq!(
            batch
                .items
                .iter()
                .map(|item| item.gallery_id)
                .collect::<Vec<_>>(),
            [9, 9]
        );
        assert_eq!(
            batch
                .items
                .iter()
                .map(|item| item.title.as_str())
                .collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert_eq!(batch.items[1].rating.to_bits(), 5.0_f32.to_bits());
    }

    #[test]
    fn duplicate_json_fields_use_the_last_value() {
        let input = r#"{"gmetadata":[{"gid":1,"gid":2,"title":"old","title":"new","title_jpn":"","category":"misc","thumb":"old","thumb":"https://ehgt.org/new","uploader":null,"posted":1,"posted":2,"filecount":3,"filecount":4,"rating":1,"rating":2,"tags":[],"tags":["last"]}]}"#;
        let item = parse(input)
            .expect("last duplicate fields should win")
            .items
            .remove(0);
        assert_eq!(item.gallery_id, 2);
        assert_eq!(item.title, "new");
        assert_eq!(item.thumbnail_key, "new");
        assert_eq!(item.posted, 2);
        assert_eq!(item.page_count, 4);
        assert_eq!(item.rating.to_bits(), 2.0_f32.to_bits());
        assert_eq!(item.tags, ["last"]);
    }

    #[test]
    fn preserves_the_exact_known_entity_category_and_thumbnail_rules() {
        assert_eq!(
            unescape_site_entities("&amp;&lt;&gt;&quot;&#039;&nbsp;&times;&unknown;&amp;lt; plain"),
            "&<>\"' ×&unknown;&lt; plain"
        );
        let cases = [
            ("misc", 0x1),
            ("Doujinshi", 0x2),
            ("MANGA", 0x4),
            ("ArtistCG", 0x8),
            ("Artist CG Sets", 0x8),
            ("Game CG", 0x10),
            ("Image Sets", 0x20),
            ("Cosplay", 0x40),
            ("Asian Porn", 0x80),
            ("Non-H", 0x100),
            ("Western", 0x200),
            ("Private", 0x400),
            (" misc ", 0x800),
            ("unknown", 0x800),
        ];
        for (index, (category, expected)) in cases.into_iter().enumerate() {
            let input = format!(
                r#"{{"gmetadata":[{}]}}"#,
                raw_item(
                    i64::try_from(index).expect("small case index should fit i64"),
                    "",
                    category,
                    "relative.jpg",
                    "null",
                    "0",
                    0,
                ),
            );
            assert_eq!(
                parse(&input).expect("category alias should parse").items[0].category,
                expected
            );
        }
        for (source, expected) in [
            ("https://ehgt.org/a.jpg", "a.jpg"),
            ("https://ehgt.org/t/a.jpg", "t/a.jpg"),
            ("https://s.exhentai.org/t/b.jpg", "b.jpg"),
            ("https://s.exhentai.org/c.jpg", "c.jpg"),
            ("t/relative.jpg", "t/relative.jpg"),
            ("relative.jpg", "relative.jpg"),
        ] {
            let input = format!(
                r#"{{"gmetadata":[{}]}}"#,
                raw_item(1, "", "misc", source, "null", "0", 0),
            );
            assert_eq!(
                parse(&input).expect("thumbnail variant should parse").items[0].thumbnail_key,
                expected
            );
        }
    }

    #[test]
    fn rejects_every_invalid_shape_with_one_body_free_error() {
        let secret = "sensitive-gallery-token";
        let valid = raw_item(1, "title", "misc", "thumb", "null", "4.5", 1);
        let wrap = |item: String| format!(r#"{{"gmetadata":[{item}]}}"#);
        let inputs = [
            String::new(),
            "null".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            r#"{"gmetadata":null}"#.to_owned(),
            r#"{"gmetadata":{}}"#.to_owned(),
            r#"{"gmetadata":[null]}"#.to_owned(),
            r#"{"gmetadata":[{}]}"#.to_owned(),
            wrap(valid.replace(r#""gid":1"#, r#""gid":9223372036854775808"#)),
            wrap(valid.replace(r#""filecount":1"#, r#""filecount":2147483648"#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":1e39"#)),
            wrap(valid.replace(r#""tags":[]"#, r#""tags":[1]"#)),
            wrap(valid.replace(r#""uploader":null"#, r#""uploader":1"#)),
            format!(r#"{{"error":"{secret}"}}"#),
        ];
        for input in inputs {
            let error = parse(&input).expect_err("invalid gallery metadata should fail");
            assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
            assert!(!error.to_string().contains(secret));
        }
    }

    #[test]
    fn accepts_quoted_numeric_ratings() {
        let input = format!(
            r#"{{"gmetadata":[{}]}}"#,
            raw_item(1, "title", "misc", "thumb", "null", r#""4.5""#, 1),
        );
        let item = parse(&input)
            .expect("quoted API numeric ratings should parse")
            .items
            .remove(0);
        assert_eq!(item.rating.to_bits(), 4.5_f32.to_bits());

        let lenient = r#"{"extra":1,"gmetadata":[{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"thumb","uploader":null,"posted":"12","filecount":-3,"rating":-1,"tags":[],"ignored":{"k":1}}]}"#;
        let parsed = parse(lenient).expect("lenient numbers and unknown fields should parse");
        assert_eq!(parsed.items[0].posted, 12);
        assert_eq!(parsed.items[0].page_count, -3);
        assert_eq!(parsed.items[0].rating.to_bits(), (-1.0_f32).to_bits());

        let valid = raw_item(1, "title", "misc", "thumb", "null", "4.5", 1);
        let wrap = |item: String| format!(r#"{{"gmetadata":[{item}]}}"#);
        for bad in [
            wrap(valid.replace(r#""posted":0"#, r#""posted":true"#)),
            wrap(valid.replace(r#""posted":0"#, r#""posted":"bad""#)),
            wrap(valid.replace(r#""posted":0"#, r#""posted":18446744073709551615"#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":true"#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":"NaN""#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":"not_a_float""#)),
            wrap(r#"{"gid":1,"title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","thumb":"t","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","posted":0,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":4.5}"#.to_owned()),
            r#"{"gmetadata":[123]}"#.to_owned(),
            r#"{"gmetadata":"x"}"#.to_owned(),
        ] {
            let err = parse(&bad).expect_err("invalid lenient/shape should fail");
            assert_eq!(err, Error::Invalid(INVALID_RESPONSE.to_owned()));
        }
    }

    fn raw_item(
        gid: i64,
        title: &str,
        category: &str,
        thumb: &str,
        uploader: &str,
        rating: &str,
        filecount: i32,
    ) -> String {
        format!(
            r#"{{"gid":{gid},"title":"{title}","title_jpn":"","category":"{category}","thumb":"{thumb}","uploader":{uploader},"posted":0,"filecount":{filecount},"rating":{rating},"tags":[]}}"#
        )
    }
}
