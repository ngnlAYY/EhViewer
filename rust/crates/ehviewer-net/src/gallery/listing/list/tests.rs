use crate::Error;

use ehviewer_domain::gallery_rules::category_value;

use super::{gallery_key, parse, parse_rating, parse_thumbnail_resolution, thumbnail_key};

const FULL_PAGE: &str = include_str!("../../../../test_data/gallery_list.html");
#[test]
fn parses_complete_offline_gallery_page() {
    let page = parse(FULL_PAGE).expect("the checked-in gallery page should parse");
    assert_eq!(page.previous.as_deref(), Some("10-2"));
    assert_eq!(page.next.as_deref(), Some("20"));
    assert_eq!(page.items.len(), 2);

    let first = &page.items[0];
    assert_eq!(first.gallery_id, 123_456);
    assert_eq!(first.token, "abcdef1234");
    assert_eq!(first.title, "Title & More");
    assert_eq!(first.thumbnail_key, "sample/one.jpg");
    assert_eq!(first.category, 0x4);
    assert_eq!(first.posted, "2026-08-02 12:00");
    assert_eq!(first.uploader.as_deref(), Some("Alice & Bob"));
    assert!(!first.disowned);
    assert!((first.rating - 2.5).abs() < f32::EPSILON);
    assert!(first.rated);
    assert_eq!(first.tags, ["language:english", "artist:sample"]);
    assert_eq!(first.page_count, 12);
    assert_eq!((first.thumbnail_width, first.thumbnail_height), (150, 200));
    assert_eq!(first.favorite_slot, 0);
    assert_eq!(first.favorite_name.as_deref(), Some("Read later"));
    assert_eq!(first.favorite_note.as_deref(), Some("Keep × 2"));

    let second = &page.items[1];
    assert_eq!(second.gallery_id, 654_321);
    assert_eq!(second.category, 0x800);
    assert!((second.rating + 1.0).abs() < f32::EPSILON);
    assert!(!second.rated);
    assert!(second.disowned);
    assert_eq!(second.page_count, 0);
    assert_eq!((second.thumbnail_width, second.thumbnail_height), (0, 0));
    assert_eq!(second.favorite_slot, -2);
}

#[test]
fn returns_typed_empty_and_warning_errors() {
    assert_eq!(
        parse("<!doctype html><html><body><div class='itg'></div></body></html>"),
        Err(Error::NoHits)
    );
    assert_eq!(
        parse(
            "<!doctype html><html><body><p class='searchwarn'>You do not have any watched tags</p></body></html>"
        ),
        Err(Error::NoWatched)
    );
    assert_eq!(
        parse("<!doctype html><html><body><p class='searchwarn'>Invalid query</p></body></html>"),
        Err(Error::Other("Invalid query".to_owned()))
    );
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
}

#[test]
fn parses_success_and_reports_a_blocked_response() {
    assert_eq!(parse(FULL_PAGE).expect("list should parse").items.len(), 2);
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
}

#[test]
fn a_gallery_link_outside_the_name_block_and_an_exhentai_uploader_are_read() {
    let page = parse(concat!(
        "<!doctype html><html><body><div class='itg'><article>",
        "<div class='glname'><span class='glink'>Elsewhere</span></div>",
        "<a href='https://exhentai.org/g/5/abcdef1234/'></a>",
        "<span class='ir' style='unknown'></span>",
        "<div class='gl3e'><a href='https://exhentai.org/uploader/bob'>Bob</a></div>",
        "<img src='cover.jpg' style='unknown'>",
        "</article></div></body></html>",
    ))
    .expect("the item should parse");
    assert_eq!(page.items[0].gallery_id, 5);
    assert_eq!(page.items[0].uploader.as_deref(), Some("Bob"));
}

#[test]
fn a_one_page_count_is_read_and_an_unknown_entity_keeps_the_raw_title() {
    let html = FULL_PAGE
        .replace("12 pages", "1 page")
        .replace("Title &amp; More", "Title &mdash; More");
    let page = parse(&html).expect("the list should parse");
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].page_count, 1);
    assert_eq!(page.items[0].title, "Title &mdash; More");
}

#[test]
fn an_item_without_a_rating_is_skipped() {
    let unrated = FULL_PAGE.replace("class=\"ir irr\"", "class=\"other\"");
    let page = parse(&unrated).expect("the other item should still parse");
    assert_eq!(
        page.items
            .iter()
            .map(|item| item.gallery_id)
            .collect::<Vec<_>>(),
        [654_321]
    );
}

#[test]
fn parses_supported_gallery_keys_and_rejects_invalid_urls() {
    assert_eq!(
        gallery_key("https://e-hentai.org/g/42/0123456789/"),
        Some((42, "0123456789".to_owned()))
    );
    assert_eq!(
        gallery_key("http://exhentai.org/mpv/7/abcdef1234"),
        Some((7, "abcdef1234".to_owned()))
    );
    assert_eq!(
        gallery_key("https://e-hentai.org/lofi/g/8/aaaabbbbcc"),
        Some((8, "aaaabbbbcc".to_owned()))
    );
    assert_eq!(gallery_key("https://example.test/g/42/0123456789"), None);
}

#[test]
fn normalizes_thumbnail_hosts_and_all_category_aliases() {
    assert_eq!(thumbnail_key("https://ehgt.org/t/a/b.jpg"), "a/b.jpg");
    assert_eq!(thumbnail_key("https://s.exhentai.org/t/c.jpg"), "c.jpg");
    assert_eq!(thumbnail_key("relative.jpg"), "relative.jpg");

    let cases = [
        ("misc", 0x1),
        ("doujinshi", 0x2),
        ("manga", 0x4),
        ("artistcg", 0x8),
        ("artist cg sets", 0x8),
        ("artist cg", 0x8),
        ("gamecg", 0x10),
        ("game cg sets", 0x10),
        ("game cg", 0x10),
        ("imageset", 0x20),
        ("image sets", 0x20),
        ("image set", 0x20),
        ("cosplay", 0x40),
        ("asianporn", 0x80),
        ("asian porn", 0x80),
        ("non-h", 0x100),
        ("western", 0x200),
        ("private", 0x400),
        ("unknown", 0x800),
    ];
    for (category, expected) in cases {
        assert_eq!(category_value(category), expected);
    }
}

#[test]
fn parses_rating_and_thumbnail_style_boundaries() {
    assert!((parse_rating("32px 0px") - 3.0).abs() < f32::EPSILON);
    assert!((parse_rating("32px 21px") - 2.5).abs() < f32::EPSILON);
    assert!((parse_rating("unknown") + 1.0).abs() < f32::EPSILON);
    assert_eq!(
        parse_thumbnail_resolution("height:200px;width:150px"),
        (200, 150)
    );
    assert_eq!(parse_thumbnail_resolution("unknown"), (0, 0));
}
