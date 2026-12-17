//! Bounded `ComicInfo` XML decoder.

use quick_xml::Reader;
use quick_xml::events::Event;

use super::{ComicInfo, InvalidXml, MAX_COMIC_INFO_BYTES, is_xml_10_char, to_simple_tags};

/// Decodes bounded `ComicInfo` XML.
///
/// Unknown direct children, including their entire nested subtrees, are ignored.
/// Missing nullable fields remain absent, missing `PageCount` defaults to zero,
/// and schema attributes are accepted but are not business data.
///
/// # Errors
///
/// Returns [`InvalidXml`] for empty, oversized, malformed, or type-invalid XML.
#[allow(
    clippy::too_many_lines,
    reason = "keeping the bounded XML event state machine together makes depth transitions auditable"
)]
pub fn decode_xml(bytes: &[u8]) -> Result<ComicInfo, InvalidXml> {
    if bytes.is_empty() || bytes.len() > MAX_COMIC_INFO_BYTES {
        return Err(InvalidXml);
    }

    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut depth = 0_usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut current = None::<(ComicInfoField, String)>;
    let mut decoded = DecodedFields::default();

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                if root_closed {
                    return Err(InvalidXml);
                }
                depth += 1;
                if depth == 1 {
                    if root_seen || start.name().as_ref() != b"ComicInfo" {
                        return Err(InvalidXml);
                    }
                    root_seen = true;
                } else if depth == 2 {
                    current = ComicInfoField::from_name(start.name().as_ref())
                        .map(|field| (field, String::new()));
                }
            }
            Ok(Event::Empty(empty)) => {
                if depth == 0 {
                    if root_seen || empty.name().as_ref() != b"ComicInfo" {
                        return Err(InvalidXml);
                    }
                    root_seen = true;
                    root_closed = true;
                } else if depth == 1
                    && let Some(field) = ComicInfoField::from_name(empty.name().as_ref())
                {
                    decoded.set(field, String::new())?;
                }
            }
            Ok(Event::Text(text)) => {
                let value = text.decode().map_err(|_| InvalidXml)?;
                let value = quick_xml::escape::unescape(&value).map_err(|_| InvalidXml)?;
                if depth == 2 {
                    if let Some((_, current_value)) = current.as_mut() {
                        current_value.push_str(&value);
                    }
                } else if (depth == 0 || root_closed) && !value.trim().is_empty() {
                    return Err(InvalidXml);
                }
            }
            Ok(Event::CData(text)) => {
                if depth == 2
                    && let Some((_, current_value)) = current.as_mut()
                {
                    current_value.push_str(&text.decode().map_err(|_| InvalidXml)?);
                }
            }
            Ok(Event::End(end)) => {
                if depth == 0 {
                    return Err(InvalidXml);
                }
                if depth == 2 {
                    if let Some((field, value)) = current.take() {
                        decoded.set(field, value)?;
                    }
                } else if depth == 1 {
                    if end.name().as_ref() != b"ComicInfo" {
                        return Err(InvalidXml);
                    }
                    root_closed = true;
                }
                depth -= 1;
            }
            Ok(Event::GeneralRef(reference)) => {
                if depth == 2
                    && let Some((_, current_value)) = current.as_mut()
                {
                    if let Some(character) = reference.resolve_char_ref().map_err(|_| InvalidXml)? {
                        if !is_xml_10_char(character) {
                            return Err(InvalidXml);
                        }
                        current_value.push(character);
                    } else {
                        let name = reference.decode().map_err(|_| InvalidXml)?;
                        current_value.push(match name.as_ref() {
                            "amp" => '&',
                            "lt" => '<',
                            "gt" => '>',
                            "apos" => '\'',
                            "quot" => '"',
                            _ => return Err(InvalidXml),
                        });
                    }
                }
            }
            Ok(Event::DocType(_)) | Err(_) => return Err(InvalidXml),
            Ok(Event::Eof) => break,
            Ok(Event::Decl(_) | Event::PI(_) | Event::Comment(_)) => {}
        }
    }

    if !root_seen || !root_closed || depth != 0 {
        return Err(InvalidXml);
    }
    let mut info = decoded.into_comic_info();
    info.simple_tags = to_simple_tags(&info);
    Ok(info)
}

#[derive(Clone, Copy)]
enum ComicInfoField {
    Series,
    AlternateSeries,
    Writer,
    Penciller,
    Genre,
    Web,
    PageCount,
    LanguageIso,
    Characters,
    Teams,
    CommunityRating,
}

impl ComicInfoField {
    fn from_name(name: &[u8]) -> Option<Self> {
        match name {
            b"Series" => Some(Self::Series),
            b"AlternateSeries" => Some(Self::AlternateSeries),
            b"Writer" => Some(Self::Writer),
            b"Penciller" => Some(Self::Penciller),
            b"Genre" => Some(Self::Genre),
            b"Web" => Some(Self::Web),
            b"PageCount" => Some(Self::PageCount),
            b"LanguageISO" => Some(Self::LanguageIso),
            b"Characters" => Some(Self::Characters),
            b"Teams" => Some(Self::Teams),
            b"CommunityRating" => Some(Self::CommunityRating),
            _ => None,
        }
    }
}

#[derive(Default)]
struct DecodedFields {
    series: Option<String>,
    alternate_series: Option<String>,
    writer: Option<Vec<String>>,
    penciller: Option<Vec<String>>,
    genre: Option<Vec<String>>,
    web: Option<String>,
    page_count: i32,
    language_iso: Option<String>,
    characters: Option<Vec<String>>,
    teams: Option<Vec<String>>,
    community_rating: Option<String>,
}

impl DecodedFields {
    fn set(&mut self, field: ComicInfoField, value: String) -> Result<(), InvalidXml> {
        match field {
            ComicInfoField::Series => self.series = Some(value),
            ComicInfoField::AlternateSeries => self.alternate_series = Some(value),
            ComicInfoField::Writer => self.writer = Some(split_tags(&value)),
            ComicInfoField::Penciller => self.penciller = Some(split_tags(&value)),
            ComicInfoField::Genre => self.genre = Some(split_tags(&value)),
            ComicInfoField::Web => self.web = Some(value),
            ComicInfoField::PageCount => {
                self.page_count = value.parse::<i32>().map_err(|_| InvalidXml)?;
            }
            ComicInfoField::LanguageIso => self.language_iso = Some(value),
            ComicInfoField::Characters => self.characters = Some(split_tags(&value)),
            ComicInfoField::Teams => self.teams = Some(split_tags(&value)),
            ComicInfoField::CommunityRating => self.community_rating = Some(value),
        }
        Ok(())
    }

    fn into_comic_info(self) -> ComicInfo {
        ComicInfo {
            series: self.series,
            alternate_series: self.alternate_series,
            writer: self.writer,
            penciller: self.penciller,
            genre: self.genre,
            web: self.web,
            page_count: self.page_count,
            language_iso: self.language_iso,
            characters: self.characters,
            teams: self.teams,
            community_rating: self.community_rating,
            simple_tags: None,
        }
    }
}

fn split_tags(value: &str) -> Vec<String> {
    value.split(", ").map(ToOwned::to_owned).collect()
}
