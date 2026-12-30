use crate::error::invalid;
use ehviewer_domain::contracts::MpvTokens;

use super::{INVALID_IMAGE_LIST, parse};

#[test]
fn parses_offline_mpv_fixture_in_page_order() {
    assert_eq!(
        parse(include_str!("../../../test_data/reader_mpv.html"))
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
        parse(r#"var imagelist = [{"k":""},{"ignored":1,"k":"first","k":"last"},{"k":"last"}];"#)
            .expect("duplicate and unknown values should parse"),
        MpvTokens {
            tokens: vec![String::new(), "last".to_owned(), "last".to_owned()]
        }
    );
}

#[test]
fn uses_the_first_marker_and_reads_past_a_semicolon_in_a_string() {
    let input = concat!(
        "prefix var imagelist = [{\"k\":\"first\"}];",
        "var imagelist = [{\"k\":\"second\"}];"
    );
    assert_eq!(
        parse(input).expect("first assignment should parse").tokens,
        ["first"]
    );
    assert_eq!(
        parse(r#"var imagelist = [{"n":"a;b.jpg","k":"before;after"}] ;"#)
            .expect("a semicolon in a string should not end the list")
            .tokens,
        ["before;after"]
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
        assert_eq!(error, invalid(INVALID_IMAGE_LIST));
        assert!(!error.to_string().contains(secret));
    }
}
