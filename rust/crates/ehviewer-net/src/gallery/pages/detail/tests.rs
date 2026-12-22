use crate::Error;
use ehviewer_domain::contracts::{GalleryTagPower, GalleryTagVote};

use super::{parse, parse_favorite_slot};

const FULL_PAGE: &str = include_str!("../../../../test_data/gallery_detail.html");
#[test]
fn parses_complete_rich_gallery_detail_from_offline_html() {
    let page = parse(FULL_PAGE).expect("the checked-in gallery detail should parse");
    let detail = &page.detail;
    assert_eq!(detail.gallery_info.gallery_id, 42);
    assert_eq!(detail.gallery_info.token, "0123456789");
    assert_eq!(detail.gallery_info.title, "Title & More");
    assert_eq!(
        detail.gallery_info.title_japanese.as_deref(),
        Some("日本語")
    );
    assert_eq!(detail.gallery_info.thumbnail_key, "sample/thumb.jpg");
    assert_eq!(detail.gallery_info.category, 4);
    assert_eq!(detail.gallery_info.posted, "2026-08-02 12:00");
    assert_eq!(detail.gallery_info.uploader.as_deref(), Some("Alice & Bob"));
    assert!(detail.gallery_info.disowned);
    assert!((detail.gallery_info.rating - 4.5).abs() < f32::EPSILON);
    assert_eq!(detail.gallery_info.page_count, 12);
    assert_eq!(detail.gallery_info.favorite_slot, 0);
    assert_eq!(
        detail.gallery_info.favorite_name.as_deref(),
        Some("Read & Later")
    );
    assert_eq!(detail.api_uid, -1);
    assert_eq!(detail.api_key.as_deref(), Some("abcdef1234"));
    assert_eq!(detail.torrent_count, 3);
    assert_eq!(
        detail.parent.as_deref(),
        Some("https://e-hentai.org/g/41/parent0001/")
    );
    assert_eq!(detail.visible.as_deref(), Some("Yes"));
    assert_eq!(detail.language.as_deref(), Some("English"));
    assert_eq!(detail.size.as_deref(), Some("12 MiB"));
    assert_eq!(detail.favorite_count, 3);
    assert_eq!(detail.rating_count, 10);
    assert_eq!(detail.newer_versions.len(), 1);
    assert_eq!(detail.newer_versions[0].gallery_id, 43);
    assert_eq!(detail.newer_versions[0].title, "New & Version");

    assert_eq!(page.tag_groups.len(), 2);
    assert_eq!(page.tag_groups[0].namespace, "artist");
    assert_eq!(page.tag_groups[0].tags[0].text, "Alice & Bob");
    assert_eq!(page.tag_groups[0].tags[0].power, GalleryTagPower::Active);
    assert_eq!(page.tag_groups[0].tags[0].vote, GalleryTagVote::Up);
    assert_eq!(page.tag_groups[0].tags[1].power, GalleryTagPower::Weak);
    assert_eq!(page.tag_groups[1].tags[0].power, GalleryTagPower::Solid);
    assert_eq!(page.tag_groups[1].tags[0].vote, GalleryTagVote::Down);
    assert_eq!(page.comments.comments.len(), 1);
    assert_eq!(page.previews.previews.len(), 2);
    assert_eq!(page.previews.total, 12);
    assert_eq!(
        page.event_html.as_deref(),
        Some("<strong>Event &amp; reward</strong>")
    );
}

#[test]
fn preserves_optional_detail_boundaries() {
    let html = FULL_PAGE
            .replace("<div id=\"eventpane\"><strong>Event &amp; reward</strong></div>", "")
            .replace("<div id=\"gdn\" style=\"opacity:0.5\"><a>Alice &amp; Bob</a></div>", "")
            .replace(
                "<div id=\"fav\">\n      <div title=\"Read &amp; Later\" style=\"background-position:0px -2px\"></div>\n    </div>",
                "<div id=\"fav\"></div>",
            )
            .replace(
                "<div id=\"gnd\">\n      <a href=\"https://e-hentai.org/g/43/abcdef1234/\">New &amp; Version</a>, added 2026-08-03<br>\n    </div>",
                "",
            );
    let page = parse(&html).expect("optional detail fields may be absent");
    assert_eq!(page.event_html, None);
    assert_eq!(page.detail.gallery_info.uploader, None);
    assert!(!page.detail.gallery_info.disowned);
    assert_eq!(page.detail.gallery_info.favorite_slot, -2);
    assert_eq!(page.detail.gallery_info.favorite_name, None);
    assert_eq!(page.detail.newer_versions, [] as [_; 0]);
}

#[test]
fn rejects_missing_or_malformed_required_detail_markup() {
    let cases = [
        ("var gid = 42;", "script metadata"),
        ("id=\"gd5\"", "download controls"),
        ("id=\"gd1\"", "thumbnail container"),
        ("id=\"gn\"", "gallery title"),
        ("id=\"gj\"", "Japanese title"),
        ("id=\"gdc\"", "gallery category"),
        ("id=\"gdd\"", "detail table"),
        ("id=\"rating_count\"", "rating count"),
        ("id=\"fav\"", "favorite control"),
        ("id=\"taglist\"", "tag table"),
    ];
    for (needle, expected) in cases {
        let html = FULL_PAGE.replacen(needle, "removed=\"true\"", 1);
        let error = parse(&html).expect_err("required detail markup must be rejected");
        assert!(error.to_string().contains(expected), "{error}");
    }

    let bad_tag = FULL_PAGE.replacen("class=\"gtl\"", "class=\"unknown\"", 1);
    assert!(
        parse(&bad_tag)
            .expect_err("unknown tag power must be rejected")
            .to_string()
            .contains("tag power")
    );
    assert!(
        parse_favorite_slot("background-position:0px -1px")
            .expect_err("favorite arithmetic underflow must be contained")
            .to_string()
            .contains("favorite slot")
    );
    assert_eq!(
        parse_favorite_slot("background-position:0px -2px")
            .expect("valid favorite slot should parse"),
        Some(0)
    );
    let mismatched_pages = FULL_PAGE.replacen(
            "<tr><td class=\"gdt1\">Length:</td><td class=\"gdt2\">12 pages</td></tr>",
            "<tr><td class=\"gdt1\">Length:</td><td class=\"gdt2\">12 pages</td></tr>\n      <tr><td class=\"gdt1\">Length:</td><td class=\"gdt2\">11 pages</td></tr>",
            1,
        );
    assert!(
        parse(&mismatched_pages)
            .expect_err("detail and preview page counts must agree")
            .to_string()
            .contains("do not match")
    );
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
    assert_eq!(
        parse(
            "<!doctype html><html><body><div class='d'>Gallery removed by uploader</div></body></html>"
        ),
        Err(Error::GalleryUnavailable(
            "Gallery removed by uploader".to_owned()
        ))
    );
}

#[test]
fn an_uploader_without_a_link_is_read_from_the_panel() {
    let html = FULL_PAGE.replace("<a>Alice &amp; Bob</a></div>", "(Disowned)</div>");
    let page = parse(&html).expect("a plain uploader panel should parse");
    assert_eq!(
        page.detail.gallery_info.uploader.as_deref(),
        Some("(Disowned)")
    );
}

#[test]
fn a_title_or_rating_count_that_cannot_be_read_is_rejected() {
    let cases = [
        ("Title &amp; More", "Title &bogus; More", "invalid entity"),
        (
            "<div id=\"rating_count\">10<",
            "<div id=\"rating_count\">ten<",
            "gallery rating count is malformed",
        ),
    ];
    for (from, to, expected) in cases {
        let error = parse(&FULL_PAGE.replace(from, to)).expect_err("unreadable detail");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn favorited_words_count_zero_and_one() {
    for (words, count) in [("Never", 0), ("Once", 1)] {
        let page = parse(&FULL_PAGE.replace("3 times", words)).expect("favorited words");
        assert_eq!(page.detail.favorite_count, count, "{words}");
    }
}

#[test]
fn detail_rows_without_a_known_key_and_value_are_ignored() {
    let rows = concat!(
        "<tr></tr>",
        "<tr><td>Posted:</td></tr>",
        "<tr><td>Posted:</td><td></td></tr>",
        "<tr><td>Colour:</td><td>Red</td></tr>",
        "</table>\n\n    <table id=\"taglist\">",
    );
    let html = FULL_PAGE.replacen("</table>\n\n    <table id=\"taglist\">", rows, 1);
    assert_ne!(html, FULL_PAGE);
    assert_eq!(
        parse(&html).expect("extra rows should parse").detail,
        parse(FULL_PAGE).expect("detail page should parse").detail
    );
}

#[test]
fn a_favorite_control_without_a_slot_position_leaves_no_slot() {
    for style in ["", " style=\"cursor:pointer\""] {
        let html = FULL_PAGE.replace(" style=\"background-position:0px -2px\"", style);
        let info = parse(&html).expect("favorite control").detail.gallery_info;
        assert_eq!(info.favorite_slot, -2, "{style}");
        assert_eq!(info.favorite_name.as_deref(), Some("Read & Later"));
    }
}

#[test]
fn parses_success_and_reports_a_blocked_response() {
    let page = parse(FULL_PAGE).expect("detail page should parse");
    assert_eq!(page.detail.gallery_info.gallery_id, 42);
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
}
