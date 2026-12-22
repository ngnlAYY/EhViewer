//! The application language as the language setting names it: `system` or a
//! language tag.

/// The value that follows the device's language.
pub const SYSTEM: &str = "system";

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
