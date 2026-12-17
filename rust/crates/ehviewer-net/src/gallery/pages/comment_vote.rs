//! Gallery-comment vote API response parsing.
//!
//! The module takes only the response JSON and returns its three numeric fields;
//! credentials, identifiers, HTTP and session state stay with the caller.

use ehviewer_domain::contracts::GalleryCommentVote;

use serde_json::{Map, Value};

use crate::gallery::Error;
use crate::gallery::lenient_i64;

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
mod tests {
    use crate::gallery::Error;
    use ehviewer_domain::contracts::GalleryCommentVote;

    use super::{INVALID_RESPONSE, parse};

    const RESPONSE: &str = include_str!("../../../test_data/gallery_comment_vote.json");
    #[test]
    fn parses_the_offline_fixture_and_ignores_unknown_fields() {
        assert_eq!(
            parse(RESPONSE).expect("checked-in comment-vote JSON should parse"),
            GalleryCommentVote {
                id: 1_234_567_890_123,
                score: -7,
                vote: 1,
            }
        );
    }

    #[test]
    fn preserves_complete_signed_ranges_without_domain_or_identity_validation() {
        let cases = [
            (i64::MIN, i32::MIN, i32::MIN),
            (-1, 0, 0),
            (i64::MAX, i32::MAX, i32::MAX),
        ];
        for (id, score, vote) in cases {
            let input =
                format!(r#"{{"comment_id":{id},"comment_score":{score},"comment_vote":{vote}}}"#);
            assert_eq!(
                parse(&input).expect("signed fields should parse"),
                GalleryCommentVote { id, score, vote }
            );
        }
    }

    #[test]
    fn accepts_quoted_numeric_fields() {
        assert_eq!(
            parse(r#"{"comment_id":"-1","comment_score":"-7","comment_vote":"0"}"#)
                .expect("quoted numeric fields should parse"),
            GalleryCommentVote {
                id: -1,
                score: -7,
                vote: 0,
            }
        );
    }

    #[test]
    fn duplicate_fields_use_the_last_value_and_unrelated_errors_are_ignored() {
        let input = r#"{
          "comment_id": 1,
          "comment_score": 2,
          "comment_vote": -1,
          "error": "ignored sensitive service text",
          "comment_id": -9,
          "comment_score": -8,
          "comment_vote": 7
        }"#;
        assert_eq!(
            parse(input).expect("last duplicate values should win"),
            GalleryCommentVote {
                id: -9,
                score: -8,
                vote: 7,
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
            "1".to_owned(),
            "{}".to_owned(),
            r#"{"comment_score":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":1}"#.to_owned(),
            r#"{"comment_id":null,"comment_score":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":"not-an-integer","comment_score":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1.5,"comment_score":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":9223372036854775808,"comment_score":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":-9223372036854775809,"comment_score":1,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":2147483648,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":"1.5","comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":"2147483648","comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":-2147483649,"comment_vote":1}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":1,"comment_vote":2147483648}"#.to_owned(),
            r#"{"comment_id":1,"comment_score":1,"comment_vote":-2147483649}"#.to_owned(),
            format!(r#"{{"error":"{secret}"}}"#),
            r#"{"comment_id":1,"comment_score":1,"comment_vote":1"#.to_owned(),
        ];
        for input in inputs {
            let error = parse(&input).expect_err("invalid comment-vote response should fail");
            assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
            assert!(!error.to_string().contains(secret));
        }
    }
}
