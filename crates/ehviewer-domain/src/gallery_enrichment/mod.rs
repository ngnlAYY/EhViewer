//! Short-language inference and gallery metadata enrichment eligibility.

use regex_lite::Regex;
use std::sync::LazyLock;

/// Eligibility facts for the extra metadata request; no settings or filters
/// run here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent eligibility facts, not mutable lifecycle state"
)]
pub struct MetadataFacts {
    /// Whether post-enrichment filtering is requested.
    pub filter: bool,
    /// Whether the pre-enrichment filter needs tags.
    pub needs_tags: bool,
    /// Whether any current gallery has tags.
    pub has_tags: bool,
    /// Whether page counts should be shown.
    pub show_pages: bool,
    /// Whether any current gallery has a page count.
    pub has_pages: bool,
    /// Whether any gallery has already been rated.
    pub has_rated: bool,
}

impl MetadataFacts {
    /// Whether the gallery list needs an extra metadata request.
    #[must_use]
    pub const fn needs_metadata(&self) -> bool {
        (self.filter && self.needs_tags && !self.has_tags)
            || (self.show_pages && !self.has_pages)
            || self.has_rated
    }
}

const CODES: [&str; 14] = [
    "EN", "ZH", "ES", "KO", "RU", "FR", "PT", "TH", "DE", "IT", "VI", "PL", "HU", "NL",
];
const TAGS: [&str; 14] = [
    "english",
    "chinese",
    "spanish",
    "korean",
    "russian",
    "french",
    "portuguese",
    "thai",
    "german",
    "italian",
    "vietnamese",
    "polish",
    "hungarian",
    "dutch",
];
const PATTERNS: [&str; 14] = [
    r"[(\[]eng(?:lish)?[)\]]|英訳",
    r"[(（\[]ch(?:inese)?[)）\]]|[汉漢]化|中[国國][语語]|中文|中国翻訳",
    r"[(\[]spanish[)\]]|[(\[]español[)\]]|スペイン翻訳",
    r"[(\[]korean?[)\]]|韓国翻訳",
    r"[(\[]rus(?:sian)?[)\]]|ロシア翻訳",
    r"[(\[]fr(?:ench)?[)\]]|フランス翻訳",
    r"[(\[]portuguese|ポルトガル翻訳",
    r"[(\[]thai(?: ภาษาไทย)?[)\]]|แปลไทย|タイ翻訳",
    r"[(\[]german[)\]]|ドイツ翻訳",
    r"[(\[]italiano?[)\]]|イタリア翻訳",
    r"[(\[]vietnamese(?: tiếng việt)?[)\]]|ベトナム翻訳",
    r"[(\[]polish[)\]]|ポーランド翻訳",
    r"[(\[]hun(?:garian)?[)\]]|ハンガリー翻訳",
    r"[(\[]dutch[)\]]|オランダ翻訳",
];
static TITLE_PATTERNS: LazyLock<[Regex; 14]> = LazyLock::new(|| {
    PATTERNS.map(|pattern| Regex::new(pattern).expect("source-controlled language pattern"))
});

/// The `language:` tag of the language filter at `index` (0 is English), the
/// text a search is prefixed with; `None` outside the fourteen languages.
#[must_use]
pub fn language_tag(index: i32) -> Option<String> {
    let index = usize::try_from(index).ok()?;
    TAGS.get(index).map(|name| format!("language:{name}"))
}

/// The number of languages the language filter offers.
pub const LANGUAGE_COUNT: usize = TAGS.len();

/// The display code of the language label a gallery detail page names
/// (`English`, `Chinese`, ...): the exact capitalized English name of one of
/// the fourteen supported languages, otherwise `None`.
#[must_use]
pub fn detail_language_code(label: &str) -> Option<&'static str> {
    TAGS.iter()
        .position(|name| {
            let mut letters = name.chars();
            letters.next().is_some_and(|first| {
                label.strip_prefix(first.to_ascii_uppercase()) == Some(letters.as_str())
            })
        })
        .map(|index| CODES[index])
}

/// Infers a display language: the first recognized `language:` tag in source
/// order, then the first matching title pattern in language priority order.
#[must_use]
pub fn infer_language(title: Option<&str>, tags: Option<&[String]>) -> Option<String> {
    if let Some(tags) = tags {
        for tag in tags {
            if let Some(index) = tag
                .strip_prefix("language:")
                .and_then(|name| TAGS.iter().position(|known| *known == name))
            {
                return Some(CODES[index].to_owned());
            }
        }
    }
    let title = title?;
    // regex-lite folds case for ASCII only, so apply simple Unicode case folding first.
    let title: String = title
        .chars()
        .map(|value| {
            let mut upper = value.to_uppercase();
            let first = upper.next().unwrap_or(value);
            let upper = if upper.next().is_none() { first } else { value };
            upper.to_lowercase().next().unwrap_or(upper)
        })
        .collect();
    TITLE_PATTERNS
        .iter()
        .position(|pattern| pattern.is_match(&title))
        .map(|index| CODES[index].to_owned())
}

#[cfg(test)]
mod tests;
