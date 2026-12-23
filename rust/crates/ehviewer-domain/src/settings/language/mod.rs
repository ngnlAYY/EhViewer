//! The application language as the language setting names it: `system` or a
//! language tag.

/// The value that follows the device's language.
pub const SYSTEM: &str = "system";

/// The language value a supported locale tag is listed under: the tag without
/// a `-US` suffix.
#[must_use]
pub fn listed_language(tag: &str) -> &str {
    tag.strip_suffix("-US").unwrap_or(tag)
}

#[cfg(test)]
mod tests;
