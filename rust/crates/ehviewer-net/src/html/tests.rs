use super::*;

#[test]
fn a_text_the_parser_cannot_hold_is_reported_as_too_long() {
    assert_eq!(
        too_long(tl::ParseError::InvalidLength).to_string(),
        "response HTML is too long"
    );
}
