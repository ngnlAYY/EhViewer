use crate::Error;
use ehviewer_domain::contracts::GalleryCommentsPage;

use super::{parse, parse_comment_time};

const FULL_PAGE: &str = include_str!("../../../../test_data/gallery_comments.html");
const WARNING_PAGE: &str = include_str!("../../../../test_data/gallery_comments_warning.html");
#[test]
fn parses_complete_and_minimal_comments_from_offline_html() {
    let page = parse(FULL_PAGE).expect("the checked-in comments page should parse");
    assert!(page.has_more);
    assert_eq!(page.comments.len(), 2);

    let first = &page.comments[0];
    assert_eq!(first.id, 123);
    assert_eq!(first.score, -7);
    assert!(first.editable);
    assert!(first.can_vote_up);
    assert!(first.voted_up);
    assert!(first.can_vote_down);
    assert!(!first.voted_down);
    assert!(!first.uploader);
    assert_eq!(first.vote_state.as_deref(), Some("Voted & noted"));
    assert_eq!(first.posted_at, 1_785_678_300_000);
    assert_eq!(first.user.as_deref(), Some("Alice & Bob"));
    assert!(first.body_html.contains("<u>underlined</u>"));
    assert!(first.body_html.contains("&amp; safe"));
    assert_eq!(first.last_edited_at, 1_785_767_400_000);

    let second = &page.comments[1];
    assert_eq!(second.id, 0);
    assert_eq!(second.score, 0);
    assert!(second.uploader);
    assert!(!second.editable);
    assert!(!second.can_vote_up);
    assert_eq!(second.vote_state, None);
    assert_eq!(second.last_edited_at, 0);
    assert!(second.body_html.contains("<b>Uploader note</b>"));
}

#[test]
fn parses_empty_comment_page_and_has_more_boundaries() {
    let no_more = parse(
            "<!doctype html><html><body><div id='cdiv'><div id='chd'><a id='postnewcomment'>Post</a></div></div></body></html>",
        )
        .expect("an empty comments page should parse");
    assert_eq!(no_more, GalleryCommentsPage::default());

    let no_control =
        parse("<!doctype html><html><body><div id='cdiv'><div id='chd'></div></div></body></html>")
            .expect("a header without a control should parse");
    assert!(!no_control.has_more);
    assert_eq!(no_control.comments, [] as [_; 0]);

    let unnamed_control = parse(
            "<!doctype html><html><body><div id='cdiv'><div id='chd'><a>More</a></div></div></body></html>",
        )
        .expect("an unnamed load-more control should keep the control");
    assert!(unnamed_control.has_more);
}

#[test]
fn returns_remote_warning_and_non_html_as_typed_errors() {
    assert_eq!(
        parse(WARNING_PAGE),
        Err(Error::Invalid("Comment access denied".to_owned()))
    );
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
}

#[test]
fn rejects_missing_or_malformed_comment_markup() {
    let cases = [
        (
            "<!doctype html><html><body></body></html>",
            "container is missing",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'></div></body></html>",
            "header is missing",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div><div id='chd'></div></div></div></body></html>",
            "not a direct child",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c6' id='comment_1'>x</div></div></div></body></html>",
            "comment header is missing",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'></div><div class='c6' id='comment_1'>x</div></div></div></body></html>",
            "posted date is missing",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'>Posted yesterday</div><div class='c6' id='comment_1'>x</div></div></div></body></html>",
            "posted date is malformed",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'>Posted on 02 August 2026, 13:45</div></div></div></body></html>",
            "body is missing",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'>Posted on 02 August 2026, 13:45</div><div class='c6' id='bad'>x</div></div></div></body></html>",
            "identifier is malformed",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'>Posted on 02 August 2026, 13:45</div><div class='c6' id='comment_-1'>x</div></div></div></body></html>",
            "identifier is malformed",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'>Posted on 02 August 2026, 13:45<a>&unknown;</a></div><div class='c6' id='comment_1'>x</div></div></div></body></html>",
            "author contains an invalid entity",
        ),
        (
            "<!doctype html><html><body><div id='cdiv'><div id='chd'></div><div class='c1'><div class='c3'>Posted on 02 August 2026, 13:45</div><div class='c7'>&unknown;</div><div class='c6' id='comment_1'>x</div></div></div></body></html>",
            "vote state contains an invalid entity",
        ),
    ];

    for (html, expected) in cases {
        let error = parse(html).expect_err("malformed comment HTML must be rejected");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn comment_dates_preserve_prefix_and_trailing_text_behavior() {
    assert_eq!(
        parse_comment_time("Posted on 02 August 2026, 13:45 by Alice", "Posted on "),
        Some(1_785_678_300_000)
    );
    assert_eq!(
        parse_comment_time("02 August 2026, 13:45", "Posted on "),
        None
    );
    assert_eq!(parse_comment_time("Posted on invalid", "Posted on "), None);
}

#[test]
fn parses_success_and_reports_the_warning_as_an_error() {
    assert_eq!(
        parse(FULL_PAGE)
            .expect("comments should parse")
            .comments
            .len(),
        2
    );
    assert_eq!(
        parse(WARNING_PAGE),
        Err(Error::Invalid("Comment access denied".to_owned()))
    );
}
