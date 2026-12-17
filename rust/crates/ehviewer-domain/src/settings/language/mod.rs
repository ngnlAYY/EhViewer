//! The application language as the language setting names it: `system` or a
//! language tag.

/// The value that follows the device's language.
pub const SYSTEM: &str = "system";

/// The language value of the application locale: `system` without one, the
/// language and country (`zh-TW`, `nb-NO`) for Chinese and Norwegian Bokmål,
/// whose scripts and spellings differ by country, and the language alone
/// otherwise.
#[must_use]
pub fn stored_language(locale: Option<(&str, &str)>) -> String {
    match locale {
        None => SYSTEM.to_owned(),
        Some((language @ ("zh" | "nb"), country)) if !country.is_empty() => {
            format!("{language}-{country}")
        }
        Some((language, _)) => language.to_owned(),
    }
}

/// The locale tag to apply for a language value; `None` follows the device.
#[must_use]
pub fn locale_tag(language: &str) -> Option<&str> {
    (language != SYSTEM).then_some(language)
}

/// The language value a supported locale tag is listed under: the tag without
/// a `-US` suffix.
#[must_use]
pub fn listed_language(tag: &str) -> &str {
    tag.strip_suffix("-US").unwrap_or(tag)
}

#[cfg(test)]
mod tests;
