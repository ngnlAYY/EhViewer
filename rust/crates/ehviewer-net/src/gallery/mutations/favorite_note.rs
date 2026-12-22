//! Add Favorites response parsing for the current gallery note.
//!
//! This module owns the first-textarea response grammar and its fixed entity
//! replacement; HTTP and session state stay with the caller.

use crate::Error;
use crate::html::captures_from;
use crate::text::unescape_site_entities;

const INVALID_RESPONSE: &str = "Favorite note response is invalid";

/// Returns the first note matching the textarea grammar.
///
/// Matching is case-sensitive, accepts arbitrary opening-tag attributes, permits
/// empty and multiline content, performs no trimming, and decodes exactly the seven
/// entities recognized by `unescape_site_entities` in one pass.
///
/// # Errors
///
/// Returns one fixed [`Error::Invalid`] when no complete matching textarea exists.
/// Source HTML and note contents are never copied into the error.
pub fn parse(html: &str) -> Result<String, Error> {
    let regex = regex!(r"<textarea[^>]*>([^<]*)</textarea>");
    let captures = captures_from(regex, html, "<textarea").ok_or_else(invalid_response)?;
    Ok(unescape_site_entities(&captures[1]).into_owned())
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
