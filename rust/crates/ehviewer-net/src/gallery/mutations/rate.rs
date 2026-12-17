//! Gallery-rating API response parsing.
//!
//! The module takes only the response JSON and returns the two numeric fields;
//! credentials, request conversion and HTTP stay with the caller.

use ehviewer_domain::contracts::GalleryRating;

use serde_json::Value;

use crate::gallery::Error;
use crate::gallery::{lenient_f64, lenient_i64};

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
mod tests {
    use crate::gallery::Error;
    use ehviewer_domain::contracts::GalleryRating;

    use super::{INVALID_RESPONSE, parse};

    const RESPONSE: &str = include_str!("../../../test_data/gallery_rate.json");
    #[test]
    fn parses_the_offline_fixture_and_ignores_unknown_fields() {
        assert_eq!(
            parse(RESPONSE).expect("checked-in gallery-rating JSON should parse"),
            GalleryRating {
                rating: 4.75,
                rating_count: 128,
            }
        );
    }

    #[test]
    fn preserves_finite_float_and_signed_count_boundaries_without_domain_validation() {
        let cases = [
            ("-0.0", i32::MIN, (-0.0_f32).to_bits()),
            ("-123.5", -1, (-123.5_f32).to_bits()),
            ("0", 0, 0_f32.to_bits()),
            ("5", i32::MAX, 5_f32.to_bits()),
            ("16777217", 7, 16_777_216_f32.to_bits()),
        ];
        for (source_rating, source_count, expected_bits) in cases {
            let input = format!(r#"{{"rating_avg":{source_rating},"rating_cnt":{source_count}}}"#);
            let parsed = parse(&input).expect("rating should parse");
            assert_eq!(parsed.rating.to_bits(), expected_bits);
            assert_eq!(parsed.rating_count, source_count);
        }
    }

    #[test]
    fn accepts_quoted_numeric_fields() {
        assert_eq!(
            parse(r#"{"rating_avg":"4.5","rating_cnt":"-7"}"#)
                .expect("quoted numeric fields should parse"),
            GalleryRating {
                rating: 4.5,
                rating_count: -7,
            }
        );
    }

    #[test]
    fn duplicate_fields_use_the_last_value_and_unrelated_errors_are_ignored() {
        let input = r#"{"rating_avg":1.0,"rating_cnt":1,"error":"ignored secret","rating_avg":4.25,"rating_cnt":2}"#;
        assert_eq!(
            parse(input).expect("last duplicate values should win"),
            GalleryRating {
                rating: 4.25,
                rating_count: 2,
            }
        );
    }

    #[test]
    fn rejects_every_invalid_shape_with_one_body_free_error() {
        let secret = "sensitive-gallery-token";
        let inputs = [
            String::new(),
            "null".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            r#"{"rating_avg":null,"rating_cnt":1}"#.to_owned(),
            r#"{"rating_avg":"not-a-number","rating_cnt":1}"#.to_owned(),
            r#"{"rating_avg":1e39,"rating_cnt":1}"#.to_owned(),
            r#"{"rating_avg":4.5,"rating_cnt":null}"#.to_owned(),
            r#"{"rating_avg":4.5,"rating_cnt":1.5}"#.to_owned(),
            r#"{"rating_avg":4.5,"rating_cnt":"1.5"}"#.to_owned(),
            r#"{"rating_avg":4.5,"rating_cnt":"2147483648"}"#.to_owned(),
            r#"{"rating_avg":4.5,"rating_cnt":2147483648}"#.to_owned(),
            r#"{"rating_avg":4.5,"rating_cnt":-2147483649}"#.to_owned(),
            format!(r#"{{"error":"{secret}"}}"#),
        ];
        for input in inputs {
            let error = parse(&input).expect_err("invalid gallery rating should fail");
            assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
            assert!(!error.to_string().contains(secret));
        }
    }
}
