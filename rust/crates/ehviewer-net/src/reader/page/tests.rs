use crate::error::invalid;
use ehviewer_domain::contracts::ReaderPage;

use super::{decode_entities, parse};
use crate::Error;

const FULL_PAGE: &str = include_str!("../../../test_data/reader_page.html");
#[test]
fn parses_complete_and_minimal_reader_pages_from_offline_html() {
    let complete = parse(FULL_PAGE).expect("the checked-in reader page should parse");
    assert_eq!(
        complete,
        ReaderPage {
            image_url: "https://img.example/page.jpg?first=1&second=2".to_owned(),
            skip_hath_key: Some("skip-key".to_owned()),
            original_image_url: Some(
                "https://img.example/fullimg/42/page.jpg?download=1&source=reader".to_owned()
            ),
            show_key: Some("show123".to_owned()),
        }
    );

    let minimal = parse(
        "<!doctype html><html><body><img src=\"minimal.jpg\" style=\"width:1px\"></body></html>",
    )
    .expect("optional reader keys may be absent");
    assert_eq!(minimal.image_url, "minimal.jpg");
    assert_eq!(minimal.skip_hath_key, None);
    assert_eq!(minimal.original_image_url, None);
    assert_eq!(minimal.show_key, None);
}

#[test]
fn parses_backslash_escaped_showpage_api_fragments() {
    let input = r#"{"i":"<img src=\"https://img.example/api.jpg?x=1&amp;y=2\" style=\"width:1px\">","s":"var showkey=\"api123\";"}"#;
    let page = parse(input).expect("escaped API markup should parse");
    assert_eq!(page.image_url, "https://img.example/api.jpg?x=1&y=2");
    assert_eq!(page.show_key.as_deref(), Some("api123"));
}

#[test]
fn decodes_known_entities_and_keeps_unknown_ones() {
    assert_eq!(
        decode_entities("&amp;&lt;&gt;&quot;&#039;&nbsp;&times;&unknown;"),
        "&<>\"' ×&unknown;"
    );
}

#[test]
fn returns_typed_errors_for_non_html_and_missing_image_markup() {
    assert_eq!(parse("blocked"), Err(Error::IpBanned("blocked".to_owned())));
    assert_eq!(
        parse("<!doctype html><html><body>missing</body></html>"),
        Err(invalid("reader page image URL is missing"))
    );
}
