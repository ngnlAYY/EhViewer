//! Gallery tag-vote API response parsing.
//!
//! The module takes only the response JSON, parses its tag-pane fragment, and
//! returns the updated tag groups; credentials and HTTP stay with the caller.

use ehviewer_domain::contracts::GalleryTags;

use serde_json::Value;
use tl::ParserOptions;

use crate::gallery::Error;
use crate::gallery::tags;

const INVALID_RESPONSE: &str = "Gallery tag vote response is invalid";

/// Parses updated gallery tag groups from one tag-vote API response.
///
/// A string `error` field takes precedence over `tagpane`, and
/// preserving the service's user-facing correction suggestions. A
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
    let Ok(dom) = tl::parse(tag_pane, ParserOptions::default()) else {
        return Err(invalid_response());
    };
    let groups = tags::parse_vote_response(&dom, dom.parser()).map_err(|_| invalid_response())?;
    Ok(GalleryTags { groups })
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests {
    use crate::gallery::Error;
    use ehviewer_domain::contracts::{GalleryTagPower, GalleryTagVote};

    use super::{INVALID_RESPONSE, parse};

    const RESPONSE: &str = include_str!("../../../test_data/gallery_tag_vote.json");
    #[test]
    fn parses_updated_groups_from_the_offline_fixture_in_source_order() {
        let tags = parse(RESPONSE).expect("checked-in tag-vote JSON should parse");
        assert_eq!(tags.groups.len(), 2);
        assert_eq!(tags.groups[0].namespace, "artist");
        assert_eq!(tags.groups[0].tags[0].text, "Alice & Bob");
        assert_eq!(tags.groups[0].tags[0].power, GalleryTagPower::Active);
        assert_eq!(tags.groups[0].tags[0].vote, GalleryTagVote::Up);
        assert_eq!(tags.groups[0].tags[1].text, "");
        assert_eq!(tags.groups[0].tags[1].power, GalleryTagPower::Weak);
        assert_eq!(tags.groups[1].namespace, "language");
        assert_eq!(tags.groups[1].tags[0].vote, GalleryTagVote::Down);
    }

    #[test]
    fn preserves_empty_results_unknown_vote_classes_and_non_string_errors() {
        for input in [
            r#"{"tagpane":"No tags have been added yet."}"#,
            r#"{"tagpane":"<table></table>"}"#,
            r#"{"error":null,"tagpane":"<table></table>"}"#,
            r#"{"error":1,"tagpane":"<table></table>"}"#,
        ] {
            assert!(
                parse(input)
                    .expect("empty response should parse")
                    .groups
                    .is_empty()
            );
        }

        let tags = parse(
            r#"{"tagpane":"<table><tr><td>artist:</td><td><div class='gt'><span class='unknown'></span>tag</div></td></tr></table>"}"#,
        )
        .expect("unknown vote marker class should map to none");
        assert_eq!(tags.groups[0].tags[0].vote, GalleryTagVote::None);
    }

    #[test]
    fn source_error_string_wins_without_copying_the_remaining_response() {
        let message = "The tag is blocked; try artist:example";
        let secret = "sensitive-gallery-token";
        let input = format!(r#"{{"error":"{message}","tagpane":"{secret}","ignored":"{secret}"}}"#);
        let error = parse(&input).expect_err("source error should win");
        assert_eq!(error, Error::Invalid(message.to_owned()));
        assert!(!error.to_string().contains(secret));
    }

    #[test]
    fn rejects_invalid_json_shapes_and_tag_grammar_with_one_fixed_error() {
        let secret = "sensitive-gallery-token";
        let inputs = [
            String::new(),
            "null".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            r#"{"tagpane":null}"#.to_owned(),
            r#"{"tagpane":1}"#.to_owned(),
            r#"{"tagpane":"<table><tr></tr></table>"}"#.to_owned(),
            r#"{"tagpane":"<table><tr><td>artist:</td><td><div class='bad'><span></span>tag</div></td></tr></table>"}"#.to_owned(),
            format!(r#"{{"tagpane":"<table><tr><td>{secret}</td></tr></table>"}}"#),
        ];
        for input in inputs {
            let error = parse(&input).expect_err("invalid tag-vote response should fail");
            assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
            assert!(!error.to_string().contains(secret));
        }
    }
}
