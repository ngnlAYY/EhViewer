use crate::Error;
use ehviewer_domain::contracts::{GalleryTagPower, GalleryTagVote};
use tl::ParserOptions;

use super::{TagGrammar, parse_detail, parse_group};

#[test]
fn detail_entrypoint_requires_taglist_and_parses_its_rows() {
    let html = "<table id='taglist'><tr><td>artist:</td><td><div class='gt'>artist</div></td></tr></table>";
    let dom = tl::parse(html, ParserOptions::default().track_ids())
        .expect("detail tag HTML should parse");
    let groups = parse_detail(&dom, dom.parser()).expect("detail tag table should parse");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].namespace, "artist");
    assert_eq!(groups[0].tags[0].text, "artist");

    let missing = tl::parse("<table></table>", ParserOptions::default().track_ids())
        .expect("missing-table HTML should parse");
    assert_eq!(
        parse_detail(&missing, missing.parser()),
        Err(Error::Invalid("gallery tag table is missing".to_owned()))
    );
}

#[test]
fn shared_grammar_preserves_alias_stripping_entities_power_vote_and_source_order() {
    let html = concat!(
        "<table><tr><td>artist:</td><td>",
        "<div class='gtl'><span class='tup'></span>Alice &amp; Bob | alias</div>",
        "<div class='gtw'><span class='tdn'></span>Second</div>",
        "<div class='gt'><span></span>Third</div>",
        "</td></tr></table>",
    );
    let dom = tl::parse(html, ParserOptions::default()).expect("tag HTML should parse");
    let parser = dom.parser();
    let row = dom
        .query_selector("tr")
        .and_then(|mut rows| rows.next())
        .expect("tag row should exist");
    let group = parse_group(row, parser, TagGrammar::VoteResponse)
        .expect("shared tag grammar should parse");

    assert_eq!(group.namespace, "artist");
    assert_eq!(group.tags.len(), 3);
    assert_eq!(group.tags[0].text, "Alice & Bob");
    assert_eq!(group.tags[0].power, GalleryTagPower::Active);
    assert_eq!(group.tags[0].vote, GalleryTagVote::Up);
    assert_eq!(group.tags[1].power, GalleryTagPower::Weak);
    assert_eq!(group.tags[1].vote, GalleryTagVote::Down);
    assert_eq!(group.tags[2].power, GalleryTagPower::Solid);
    assert_eq!(group.tags[2].vote, GalleryTagVote::None);
}

#[test]
fn detail_and_vote_response_keep_their_distinct_text_and_marker_rules() {
    let empty_text = "<table><tr><td>artist:</td><td><div class='gt'><span></span> | alias</div></td></tr></table>";
    assert!(parse_one(empty_text, TagGrammar::VoteResponse).is_ok());
    assert_eq!(
        parse_one(empty_text, TagGrammar::Detail),
        Err(Error::Invalid("gallery tag text is empty".to_owned()))
    );

    let missing_marker =
        "<table><tr><td>artist:</td><td><div class='gt'>artist</div></td></tr></table>";
    assert!(parse_one(missing_marker, TagGrammar::Detail).is_ok());
    assert_eq!(
        parse_one(missing_marker, TagGrammar::VoteResponse),
        Err(Error::Invalid(
            "gallery tag vote marker is missing".to_owned()
        ))
    );
}

#[test]
fn rejects_every_malformed_shared_row_field() {
    let cases = [
        ("<table><tr></tr></table>", "namespace"),
        (
            "<table><tr><td>artist</td><td></td></tr></table>",
            "namespace",
        ),
        ("<table><tr><td>artist:</td></tr></table>", "values"),
        (
            "<table><tr><td>artist:</td><td><div class='bad'><span></span>tag</div></td></tr></table>",
            "power",
        ),
        (
            "<table><tr><td>artist:</td><td><div class='gt'><span></span>&invalid;</div></td></tr></table>",
            "entity",
        ),
    ];
    for (html, expected) in cases {
        let error = parse_one(html, TagGrammar::Detail)
            .expect_err("malformed shared tag markup should fail");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

fn parse_one(
    html: &str,
    grammar: TagGrammar,
) -> Result<ehviewer_domain::contracts::GalleryTagGroup, Error> {
    let Ok(dom) = tl::parse(html, ParserOptions::default()) else {
        return Err(Error::Invalid("test tag HTML is invalid".to_owned()));
    };
    let Some(mut rows) = dom.query_selector("tr") else {
        return Err(Error::Invalid("test tag row is missing".to_owned()));
    };
    let Some(row) = rows.next() else {
        return Err(Error::Invalid("test tag row is missing".to_owned()));
    };
    parse_group(row, dom.parser(), grammar)
}
