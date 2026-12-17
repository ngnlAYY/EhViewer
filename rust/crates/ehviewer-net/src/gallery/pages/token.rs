//! Gallery-token API response parsing.
//!
//! This module owns the remote JSON response grammar. Returned tokens are
//! sensitive capabilities and are never copied into errors or logs.

use ehviewer_domain::contracts::GalleryToken;

use crate::gallery::Error;
use serde::Deserialize;
use serde_json::Value;

const INVALID_RESPONSE: &str = "Gallery token response is invalid";
const REQUEST_FAILED: &str = "Gallery token request failed";

/// Returns the first gallery token from an API response.
///
/// The complete `tokenlist` is decoded before the first entry is selected, so a
/// malformed later item still rejects the success shape. Unknown fields are
/// ignored. The source `gid` must fit in a signed 64-bit integer but is otherwise
/// ignored. Empty and opaque token strings are
/// preserved without unevidenced format checks.
///
/// # Errors
///
/// Returns a fixed [`Error::Invalid`] for source-declared failures or malformed
/// JSON. Response text, service messages, and gallery tokens are never included
/// in the error.
pub fn parse(input: &str) -> Result<GalleryToken, Error> {
    let value: Value = serde_json::from_str(input).map_err(|_| invalid_response())?;
    if !value.is_object() {
        return Err(invalid_response());
    }

    if let Ok(response) = TokenResponse::deserialize(&value)
        && let Some(item) = response.token_list.into_iter().next()
    {
        return Ok(GalleryToken { token: item.token });
    }

    Err(classify_failure(&value))
}

fn classify_failure(value: &Value) -> Error {
    if FailureResponse::deserialize(value).is_ok() {
        Error::Invalid(REQUEST_FAILED.to_owned())
    } else {
        invalid_response()
    }
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[derive(Deserialize)]
struct TokenResponse {
    #[serde(rename = "tokenlist")]
    token_list: Vec<TokenItem>,
}

#[derive(Deserialize)]
struct TokenItem {
    #[serde(rename = "gid")]
    _gallery_id: i64,
    token: String,
}

#[derive(Deserialize)]
struct FailureResponse {
    #[serde(default, rename = "error")]
    _error: Option<String>,
    #[serde(default, rename = "tagpane")]
    _tag_pane: Option<String>,
}

#[cfg(test)]
mod tests {
    use crate::gallery::Error;
    use ehviewer_domain::contracts::GalleryToken;

    use super::{INVALID_RESPONSE, REQUEST_FAILED, parse};

    const RESPONSE: &str = include_str!("../../../test_data/gallery_token.json");
    #[test]
    fn parses_the_first_token_from_the_offline_fixture() {
        assert_eq!(
            parse(RESPONSE).expect("checked-in gallery-token JSON should parse"),
            GalleryToken {
                token: "0439fa3666".to_owned()
            }
        );
    }

    #[test]
    fn preserves_opaque_empty_and_unicode_tokens_without_validating_gid() {
        let cases = [(i64::MIN, ""), (0, "opaque token"), (i64::MAX, "令牌")];
        for (gallery_id, expected) in cases {
            let input = format!(r#"{{"tokenlist":[{{"gid":{gallery_id},"token":"{expected}"}}]}}"#);
            assert_eq!(parse(&input).expect("token should parse").token, expected);
        }
    }

    #[test]
    fn decodes_every_item_before_selecting_the_first() {
        let input = r#"{"tokenlist":[{"gid":1,"token":"first"},{"gid":"bad","token":"later"}]}"#;
        assert_eq!(parse(input), Err(Error::Invalid(REQUEST_FAILED.to_owned())));
    }

    #[test]
    fn maps_failure_objects_to_a_sanitized_service_failure() {
        let secret = "sensitive-gallery-token";
        let inputs = [
            format!(r#"{{"error":"failed for {secret}"}}"#),
            "{}".to_owned(),
            r#"{"error":null}"#.to_owned(),
            r#"{"tagpane":"ignored"}"#.to_owned(),
            r#"{"tokenlist":[]}"#.to_owned(),
            r#"{"tokenlist":[{"gid":9223372036854775808,"token":"value"}]}"#.to_owned(),
            r#"{"tokenlist":[{"gid":1,"token":null}]}"#.to_owned(),
        ];

        for input in inputs {
            let error = parse(&input).expect_err("failure object should fail safely");
            assert_eq!(error, Error::Invalid(REQUEST_FAILED.to_owned()));
            assert!(!error.to_string().contains(secret));
        }
    }

    #[test]
    fn rejects_non_objects_and_invalid_failure_fields_without_leaking_input() {
        let secret = "sensitive-gallery-token";
        let inputs = [
            String::new(),
            "null".to_owned(),
            "[]".to_owned(),
            "1".to_owned(),
            "{".to_owned(),
            format!(r#"{{"error":1,"token":"{secret}"}}"#),
            r#"{"tagpane":1}"#.to_owned(),
        ];

        for input in inputs {
            let error = parse(&input).expect_err("invalid response should fail safely");
            assert_eq!(
                error,
                Error::Invalid(INVALID_RESPONSE.to_owned()),
                "{input}"
            );
            assert!(!error.to_string().contains(secret));
        }
    }
}
