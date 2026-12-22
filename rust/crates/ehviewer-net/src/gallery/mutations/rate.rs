//! Gallery-rating API response parsing.
//!
//! The module takes only the response JSON and returns the two numeric fields;
//! credentials, request conversion and HTTP stay with the caller.

use ehviewer_domain::contracts::GalleryRating;

use serde_json::Value;

use crate::Error;
use crate::gallery::lenient::{lenient_f64, lenient_i64};

const INVALID_RESPONSE: &str = "Gallery rating response is invalid";

/// Parses the updated average rating and rating count.
///
/// Unknown fields are ignored,
/// duplicate fields use the final JSON value, and numeric strings are accepted.
/// The average accepts any finite value representable as `f32`, while the count
/// accepts the complete signed 32-bit range. No gallery-specific rating or count
/// range is imposed here.
///
/// # Errors
///
/// Returns a fixed [`Error::Invalid`] for malformed JSON, a non-object root,
/// missing/null/wrong fields, a non-finite `f32` conversion, or a count outside the
/// signed 32-bit range. Response text is never included in the error.
pub fn parse(input: &str) -> Result<GalleryRating, Error> {
    let Ok(value) = serde_json::from_str::<Value>(input) else {
        return Err(invalid_response());
    };
    let Some(object) = value.as_object() else {
        return Err(invalid_response());
    };
    let Some(rating) = object.get("rating_avg").and_then(lenient_f64) else {
        return Err(invalid_response());
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "rating is intentionally narrowed to f32"
    )]
    let rating = rating as f32;
    if !rating.is_finite() {
        return Err(invalid_response());
    }
    let Some(rating_count) = object
        .get("rating_cnt")
        .and_then(lenient_i64)
        .and_then(|count| i32::try_from(count).ok())
    else {
        return Err(invalid_response());
    };
    Ok(GalleryRating {
        rating,
        rating_count,
    })
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
