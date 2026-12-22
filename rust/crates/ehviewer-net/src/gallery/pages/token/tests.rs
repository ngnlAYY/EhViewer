use crate::Error;
use ehviewer_domain::contracts::GalleryToken;

use super::{INVALID_RESPONSE, REQUEST_FAILED, parse};

const RESPONSE: &str = include_str!("../../../../test_data/gallery_token.json");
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
