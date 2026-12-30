use crate::Error;
use ehviewer_domain::contracts::GalleryPreview;

use super::{parse, parse_preview};

const FULL_PAGE: &str = include_str!("../../../../test_data/gallery_preview.html");
const UNAVAILABLE_PAGE: &str =
    include_str!("../../../../test_data/gallery_preview_unavailable.html");
#[test]
fn parses_standalone_and_sprite_previews_from_offline_html() {
    let page = parse(FULL_PAGE).expect("the checked-in preview page should parse");
    assert_eq!(page.total, 12);
    assert_eq!(page.previews.len(), 2);
    assert_eq!(
        page.previews[0],
        GalleryPreview::v1("https://img.example/one.jpg", 0, "abcdef1234")
    );
    assert_eq!(
        page.previews[1],
        GalleryPreview::v2("https://img.example/sprite.jpg", 1, "", 16, 80, 120)
    );
}

#[test]
fn returns_typed_unavailable_and_non_html_errors() {
    assert_eq!(
        parse(UNAVAILABLE_PAGE),
        Err(Error::GalleryUnavailable(
            "Gallery removed by uploader".to_owned()
        ))
    );
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
}

#[test]
fn reads_the_total_of_a_one_page_gallery() {
    let html = concat!(
        "<!doctype html><html><body><div id='gdt'><a href='#page1'>",
        "<div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div>",
        "<table id='gdd'><tr><td class='gdt2'>1 page</td></tr></table></body></html>",
    );
    assert_eq!(parse(html).expect("one page should parse").total, 1);
}

#[test]
fn ignores_an_empty_unavailable_marker() {
    let html = FULL_PAGE.replacen("<body>", "<body><div class='d'></div>", 1);
    assert_eq!(
        parse(&html).expect("empty marker should be ignored").total,
        12
    );
}

#[test]
fn rejects_missing_or_malformed_preview_markup() {
    let cases = [
        (
            "<!doctype html><html><body><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "container is missing",
        ),
        (
            "<!doctype html><html><body><div id='gdt'></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "has no previews",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><div></div></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "link is missing",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='bad'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "link is malformed",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page0'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "position is invalid",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "image is missing",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "style is missing",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='bad'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "style is malformed",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:0px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "width is invalid",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:1px;height:1px;background:url(x) -999999999999999999999px 0'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "offset is invalid",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div></body></html>",
            "detail table is missing",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page1'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>unknown</td></div></body></html>",
            "page count",
        ),
        (
            "<!doctype html><html><body><div id='gdt'><a href='#page2'><div title='x' style='width:1px;height:1px;background:url(x)'></div></a></div><div id='gdd'><td class='gdt2'>1 pages</td></div></body></html>",
            "exceeds the total",
        ),
    ];

    for (html, expected) in cases {
        let error = parse(html).expect_err("malformed preview HTML must be rejected");
        assert!(error.to_string().contains(expected), "{error}");
    }

    let dom = tl::parse("<!doctype html><html></html>", tl::ParserOptions::default())
        .expect("test HTML should parse");
    assert!(
        parse_preview(None, dom.parser())
            .expect_err("an absent entry must be rejected")
            .to_string()
            .contains("not an anchor")
    );
}

#[test]
fn parses_success_and_reports_an_unavailable_gallery() {
    assert_eq!(parse(FULL_PAGE).expect("preview should parse").total, 12);
    assert_eq!(
        parse(UNAVAILABLE_PAGE),
        Err(Error::GalleryUnavailable(
            "Gallery removed by uploader".to_owned()
        ))
    );
}
