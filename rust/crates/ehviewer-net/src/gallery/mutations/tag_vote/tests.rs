use crate::Error;
use ehviewer_domain::contracts::{GalleryTagPower, GalleryTagVote};

use super::{INVALID_RESPONSE, parse};

const RESPONSE: &str = include_str!("../../../../test_data/gallery_tag_vote.json");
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
        assert_eq!(
            parse(input).expect("empty response should parse").groups,
            [] as [_; 0]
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
