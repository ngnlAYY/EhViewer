//! Add Favorites response parsing for the current gallery note.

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
/// Returns a fixed [`Error::Other`] when no complete textarea exists.
pub fn parse(html: &str) -> Result<String, Error> {
    let regex = regex!(r"<textarea[^>]*>([^<]*)</textarea>");
    let captures = captures_from(regex, html, "<textarea").ok_or_else(invalid_response)?;
    Ok(unescape_site_entities(&captures[1]).into_owned())
}

fn invalid_response() -> Error {
    Error::Other(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
