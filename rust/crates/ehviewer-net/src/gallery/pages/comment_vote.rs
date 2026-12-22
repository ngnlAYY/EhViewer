//! Gallery-comment vote API response parsing.
//!
//! The module takes only the response JSON and returns its three numeric fields;
//! credentials, identifiers, HTTP and session state stay with the caller.

use ehviewer_domain::contracts::GalleryCommentVote;

use serde_json::{Map, Value};

use crate::Error;
use crate::gallery::lenient::lenient_i64;

const INVALID_RESPONSE: &str = "Gallery comment vote response is invalid";

/// Parses the updated comment identifier, score, and vote state.
///
/// All three source fields
/// are required signed integers or quoted integer strings, unknown fields are
/// ignored, and duplicate fields use their final JSON value. No positivity,
/// vote-direction, score, or request-identity policy is imposed here.
///
/// # Errors
///
/// Returns one fixed [`Error::Invalid`] for malformed JSON, a non-object root,
/// missing/null/wrong fields, or values outside the matching integer width.
/// Response text and remote error fields are never included in the failure.
pub fn parse(input: &str) -> Result<GalleryCommentVote, Error> {
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(input) else {
        return Err(invalid_response());
    };
    let Some(id) = signed_i64(&object, "comment_id") else {
        return Err(invalid_response());
    };
    let Some(score) = signed_i32(&object, "comment_score") else {
        return Err(invalid_response());
    };
    let Some(vote) = signed_i32(&object, "comment_vote") else {
        return Err(invalid_response());
    };
    Ok(GalleryCommentVote { id, score, vote })
}

fn signed_i64(object: &Map<String, Value>, field: &str) -> Option<i64> {
    object.get(field).and_then(lenient_i64)
}

fn signed_i32(object: &Map<String, Value>, field: &str) -> Option<i32> {
    signed_i64(object, field).and_then(|value| i32::try_from(value).ok())
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
