//! Gallery tag-vote API response parsing.
//!
//! The module takes only the response JSON, parses its tag-pane fragment, and
//! returns the updated tag groups; credentials and HTTP stay with the caller.

use ehviewer_domain::contracts::GalleryTags;

use serde_json::Value;

use crate::Error;
use crate::gallery::tags;
use crate::html::parse as parse_html;

const INVALID_RESPONSE: &str = "Gallery tag vote response is invalid";

/// Parses updated gallery tag groups from one tag-vote API response.
///
/// A string `error` field takes precedence over `tagpane` and is returned as it
/// is, which preserves the service's user-facing correction suggestions. A
/// missing or non-string error is ignored. The tag-pane parser preserves group and
/// tag order, alias stripping, supported entities, empty tag text, and vote
/// marker requirements.
///
/// # Errors
///
/// Returns the source error string as [`Error::Invalid`] when present. Malformed
/// JSON, a missing/non-string `tagpane`, malformed fragment HTML, or an invalid tag
/// row returns a fixed error that never contains response JSON or HTML.
pub fn parse(input: &str) -> Result<GalleryTags, Error> {
    let value: Value = serde_json::from_str(input).map_err(|_| invalid_response())?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(Error::Invalid(error.to_owned()));
    }
    let tag_pane = value
        .get("tagpane")
        .and_then(Value::as_str)
        .ok_or_else(invalid_response)?;
    let dom = parse_html(tag_pane, false)?;
    let groups = tags::parse_vote_response(&dom, dom.parser()).map_err(|_| invalid_response())?;
    Ok(GalleryTags { groups })
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
