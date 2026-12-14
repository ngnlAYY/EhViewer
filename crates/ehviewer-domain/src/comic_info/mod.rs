//! `ComicInfo` projection and XML encoding.
//!
//! The caller owns paths and gallery URLs. This module owns gallery-tag
//! projection, simple-tag projection, stable rating formatting, and bounded
//! `ComicInfo` XML.

use std::fmt;

mod decode;

pub use decode::decode_xml;

/// Maximum accepted or produced `ComicInfo` XML length.
pub const MAX_COMIC_INFO_BYTES: usize = 512 * 1024;
/// `ComicInfo` 2.0 XML Schema instance namespace.
pub const XML_SCHEMA_INSTANCE: &str = "http://www.w3.org/2001/XMLSchema-instance";
/// `ComicInfo` 2.0 schema location written into the XML root.
pub const XML_SCHEMA_LOCATION: &str =
    "https://raw.githubusercontent.com/anansi-project/comicinfo/main/schema/v2.0/ComicInfo.xsd";

/// The XML is empty, oversized, malformed or type-invalid, or a field cannot be encoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidXml;

impl fmt::Display for InvalidXml {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid ComicInfo XML")
    }
}

impl std::error::Error for InvalidXml {}

/// Portable `ComicInfo` fields used by archive metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComicInfo {
    /// Primary gallery title.
    pub series: Option<String>,
    /// Alternate gallery title.
    pub alternate_series: Option<String>,
    /// Group tags.
    pub writer: Option<Vec<String>>,
    /// Artist and cosplayer tags.
    pub penciller: Option<Vec<String>>,
    /// Gendered, location, and other tags.
    pub genre: Option<Vec<String>>,
    /// Gallery URL.
    pub web: Option<String>,
    /// Declared image-page count.
    pub page_count: i32,
    /// Lowercase simple language label.
    pub language_iso: Option<String>,
    /// Character tags.
    pub characters: Option<Vec<String>>,
    /// Parody tags.
    pub teams: Option<Vec<String>>,
    /// Locale-independent one-decimal rating text.
    pub community_rating: Option<String>,
    /// Flattened tags in writer-to-team field order.
    pub simple_tags: Option<Vec<String>>,
}

/// Strength of one structured gallery tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComicInfoTagPower {
    /// Normal-strength tag.
    Solid,
    /// Positively reinforced tag.
    Active,
    /// Weak tag omitted by detailed-gallery projection.
    Weak,
}

/// One structured gallery tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComicInfoTag {
    /// Source tag text.
    pub text: String,
    /// Source tag strength.
    pub power: ComicInfoTagPower,
}

/// One source namespace and its structured tags.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComicInfoTagGroup {
    /// Stable source namespace value.
    pub namespace: String,
    /// Tags in source order.
    pub tags: Vec<ComicInfoTag>,
}

/// Gallery metadata to project into `ComicInfo`.
#[derive(Clone, Debug, PartialEq)]
pub struct GalleryInfo {
    /// Primary gallery title.
    pub title: Option<String>,
    /// Optional alternate title.
    pub title_jpn: Option<String>,
    /// Gallery URL.
    pub web: String,
    /// Source rating with `f32` precision.
    pub rating: f32,
    /// Source page count.
    pub pages: i32,
    /// Optional derived language label.
    pub simple_language: Option<String>,
    /// Listing-style namespace-prefixed tags.
    pub simple_tags: Option<Vec<String>>,
    /// Detailed structured tags. Presence, including an empty list, selects detail semantics.
    pub tag_groups: Option<Vec<ComicInfoTagGroup>>,
}

/// Projects gallery fields and either structured or simple tags into `ComicInfo`.
#[must_use]
pub fn from_gallery(gallery: GalleryInfo) -> ComicInfo {
    let mut artists = Vec::new();
    let mut groups = Vec::new();
    let mut characters = Vec::new();
    let mut parodies = Vec::new();
    let mut other_tags = Vec::new();

    if let Some(tag_groups) = gallery.tag_groups {
        for group in tag_groups {
            for tag in group
                .tags
                .into_iter()
                .filter(|tag| tag.text != "original" && tag.power != ComicInfoTagPower::Weak)
            {
                project_tag(
                    &group.namespace,
                    tag.text,
                    &mut artists,
                    &mut groups,
                    &mut characters,
                    &mut parodies,
                    &mut other_tags,
                );
            }
        }
    } else if let Some(simple_tags) = gallery.simple_tags {
        for value in simple_tags {
            let Some((namespace, tag)) = value.split_once(':') else {
                continue;
            };
            if namespace == "parody" && tag == "original" {
                continue;
            }
            project_tag(
                namespace,
                tag.to_owned(),
                &mut artists,
                &mut groups,
                &mut characters,
                &mut parodies,
                &mut other_tags,
            );
        }
    }

    let mut info = ComicInfo {
        series: gallery.title,
        alternate_series: gallery.title_jpn.filter(|title| !title.trim().is_empty()),
        writer: some_nonempty(groups),
        penciller: some_nonempty(artists),
        genre: some_nonempty(other_tags),
        web: Some(gallery.web),
        page_count: gallery.pages,
        language_iso: gallery
            .simple_language
            .map(|language| language.to_lowercase()),
        characters: some_nonempty(characters),
        teams: some_nonempty(parodies),
        community_rating: Some(format_rating(gallery.rating)),
        simple_tags: None,
    };
    info.simple_tags = to_simple_tags(&info);
    info
}

/// Flattens simple tags in writer, penciller, genre, character, and team order.
#[must_use]
pub fn to_simple_tags(info: &ComicInfo) -> Option<Vec<String>> {
    let tags = [
        info.writer.as_ref(),
        info.penciller.as_ref(),
        info.genre.as_ref(),
        info.characters.as_ref(),
        info.teams.as_ref(),
    ]
    .into_iter()
    .flatten()
    .flatten()
    .cloned()
    .collect::<Vec<_>>();
    some_nonempty(tags)
}

/// Encodes the UTF-8 `ComicInfo` XML representation.
///
/// # Errors
///
/// Returns [`InvalidXml`] when a field contains an XML 1.0-invalid scalar or the
/// result exceeds the `ComicInfo` byte budget.
pub fn encode_xml(info: &ComicInfo) -> Result<Vec<u8>, InvalidXml> {
    let mut xml = format!(
        "<?xml version='1.0' encoding='UTF-8' ?>\n<ComicInfo xmlns:xsi=\"{XML_SCHEMA_INSTANCE}\" xsi:noNamespaceSchemaLocation=\"{XML_SCHEMA_LOCATION}\">"
    );
    push_optional_text(&mut xml, "Series", info.series.as_deref())?;
    push_optional_text(
        &mut xml,
        "AlternateSeries",
        info.alternate_series.as_deref(),
    )?;
    push_optional_list(&mut xml, "Writer", info.writer.as_deref())?;
    push_optional_list(&mut xml, "Penciller", info.penciller.as_deref())?;
    push_optional_list(&mut xml, "Genre", info.genre.as_deref())?;
    push_optional_text(&mut xml, "Web", info.web.as_deref())?;
    push_text(&mut xml, "PageCount", &info.page_count.to_string())?;
    push_optional_text(&mut xml, "LanguageISO", info.language_iso.as_deref())?;
    push_optional_list(&mut xml, "Characters", info.characters.as_deref())?;
    push_optional_list(&mut xml, "Teams", info.teams.as_deref())?;
    push_optional_text(
        &mut xml,
        "CommunityRating",
        info.community_rating.as_deref(),
    )?;
    xml.push_str("\n</ComicInfo>");
    if xml.len() > MAX_COMIC_INFO_BYTES {
        return Err(InvalidXml);
    }
    Ok(xml.into_bytes())
}

fn project_tag(
    namespace: &str,
    tag: String,
    artists: &mut Vec<String>,
    groups: &mut Vec<String>,
    characters: &mut Vec<String>,
    parodies: &mut Vec<String>,
    other_tags: &mut Vec<String>,
) {
    match namespace {
        "artist" | "cosplayer" => artists.push(tag),
        "group" => groups.push(tag),
        "character" => characters.push(tag),
        "parody" => parodies.push(tag),
        "location" | "other" => other_tags.push(tag),
        "female" => other_tags.push(format!("f:{tag}")),
        "male" => other_tags.push(format!("m:{tag}")),
        "mixed" => other_tags.push(format!("x:{tag}")),
        _ => {}
    }
}

fn format_rating(rating: f32) -> String {
    if rating.is_nan() {
        "NaN".to_owned()
    } else if rating == f32::INFINITY {
        "Infinity".to_owned()
    } else if rating == f32::NEG_INFINITY {
        "-Infinity".to_owned()
    } else {
        format!("{rating:.1}")
    }
}

fn some_nonempty(values: Vec<String>) -> Option<Vec<String>> {
    (!values.is_empty()).then_some(values)
}

fn push_optional_list(
    xml: &mut String,
    name: &str,
    values: Option<&[String]>,
) -> Result<(), InvalidXml> {
    if let Some(values) = values {
        push_text(xml, name, &values.join(", "))?;
    }
    Ok(())
}

fn push_optional_text(xml: &mut String, name: &str, value: Option<&str>) -> Result<(), InvalidXml> {
    if let Some(value) = value {
        push_text(xml, name, value)?;
    }
    Ok(())
}

fn push_text(xml: &mut String, name: &str, value: &str) -> Result<(), InvalidXml> {
    if !value.chars().all(is_xml_10_char) {
        return Err(InvalidXml);
    }
    xml.push('\n');
    xml.push_str("  <");
    xml.push_str(name);
    if value.is_empty() {
        xml.push_str(" />");
        return Ok(());
    }
    xml.push('>');
    for character in value.chars() {
        match character {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            _ => xml.push(character),
        }
    }
    xml.push_str("</");
    xml.push_str(name);
    xml.push('>');
    Ok(())
}

const fn is_xml_10_char(character: char) -> bool {
    matches!(character, '\u{9}' | '\u{a}' | '\u{d}')
        || matches!(character as u32, 0x20..=0xd7ff | 0xe000..=0xfffd | 0x1_0000..=0x10_ffff)
}

#[cfg(test)]
mod tests;
