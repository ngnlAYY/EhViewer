//! Gallery multi-page-viewer token parsing.
//!
//! This module owns only the source response grammar. Tokens are sensitive
//! path capabilities and are never copied into errors or logs.

use ehviewer_domain::contracts::MpvTokens;
use serde_json::{Map, Value};

use crate::Error;

const IMAGE_LIST_MARKER: &str = "var imagelist = ";
const INVALID_IMAGE_LIST: &str = "MPV image list is invalid";

/// Extracts the first MPV image-list assignment and returns its page tokens.
///
/// Source order, duplicate tokens, empty strings, and unknown item fields are
/// preserved. The exact case-sensitive marker is required; markerless input is
/// rejected.
///
/// # Errors
///
/// Returns a sanitized [`Error::Failed`] when the marker or terminating
/// semicolon is missing, the JSON shape is invalid, or any item lacks a string
/// `k` field. Response text and tokens are never included in the error.
pub fn parse(input: &str) -> Result<MpvTokens, Error> {
    let json_start = input
        .find(IMAGE_LIST_MARKER)
        .map(|index| index + IMAGE_LIST_MARKER.len())
        .ok_or_else(invalid_image_list)?;
    let json_end = input[json_start..]
        .find(';')
        .map(|offset| json_start + offset)
        .ok_or_else(invalid_image_list)?;
    let items: Vec<Map<String, Value>> =
        serde_json::from_str(&input[json_start..json_end]).map_err(|_| invalid_image_list())?;
    let tokens = items
        .into_iter()
        .map(|item| {
            item.get("k")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(invalid_image_list)
        })
        .collect::<Result<_, _>>()?;
    Ok(MpvTokens { tokens })
}

fn invalid_image_list() -> Error {
    Error::failed(INVALID_IMAGE_LIST)
}

#[cfg(test)]
mod tests {
    use ehviewer_domain::contracts::MpvTokens;

    use super::{INVALID_IMAGE_LIST, parse};
    use crate::Error;

    #[test]
    fn parses_offline_mpv_fixture_in_page_order() {
        assert_eq!(
            parse(include_str!("../../test_data/reader_mpv.html"))
                .expect("offline MPV fixture should parse"),
            MpvTokens {
                tokens: vec![
                    "0123456789".to_owned(),
                    "abcdef0123".to_owned(),
                    "0123456789".to_owned(),
                ]
            }
        );
    }

    #[test]
    fn preserves_empty_lists_empty_tokens_unknown_fields_and_duplicate_keys() {
        assert_eq!(
            parse("var imagelist = [];").expect("empty image list should succeed"),
            MpvTokens { tokens: Vec::new() }
        );
        assert_eq!(
            parse(
                r#"var imagelist = [{"k":""},{"ignored":1,"k":"first","k":"last"},{"k":"last"}];"#
            )
            .expect("duplicate and unknown values should parse"),
            MpvTokens {
                tokens: vec![String::new(), "last".to_owned(), "last".to_owned()]
            }
        );
    }

    #[test]
    fn uses_the_first_marker_and_first_following_semicolon() {
        let input = concat!(
            "prefix var imagelist = [{\"k\":\"first\"}];",
            "var imagelist = [{\"k\":\"second\"}];"
        );
        assert_eq!(
            parse(input).expect("first assignment should parse").tokens,
            ["first"]
        );
        assert_eq!(
            parse(r#"var imagelist = [{"k":"before;after"}];"#),
            Err(Error::failed(INVALID_IMAGE_LIST))
        );
    }

    #[test]
    fn rejects_missing_boundaries_and_invalid_json_shapes_without_leaking_input() {
        let secret = "sensitive-page-token";
        for input in [
            "",
            r#"123456789012345[{"k":"fixed-offset"}];"#,
            r#"var imagelist = [{"k":"missing terminator"}]"#,
            "var imagelist = null;",
            "var imagelist = {};",
            "var imagelist = [1];",
            "var imagelist = [{}];",
            "var imagelist = [{\"k\":null}];",
            "var imagelist = [{\"k\":1}];",
            "var imagelist = [{\"k\":\"value\"},];",
            &format!("var imagelist = [{{\"k\":\"{secret}}} trailing];"),
        ] {
            let error = parse(input).expect_err("invalid MPV input should fail");
            assert_eq!(error, Error::failed(INVALID_IMAGE_LIST));
            assert!(!error.to_string().contains(secret));
        }
    }
}
