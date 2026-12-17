//! Reader image-source response parsing.

use std::borrow::Cow;

use ehviewer_domain::contracts::ReaderPage;

use crate::Error;

/// Parses the image URLs and retry keys embedded in one reader-page response.
///
/// Direct gallery-page HTML is attempted first. If its required image markup is
/// absent and the response contains JSON escape characters, the parser retries
/// after removing backslashes to read the `showpage` API's JSON-escaped fragments.
///
/// # Errors
///
/// Returns [`Error::IpBanned`] when the response contains no HTML fragment,
/// or [`Error::Failed`] when required image markup is absent.
pub fn parse(input: &str) -> Result<ReaderPage, Error> {
    match parse_html_fragment(input) {
        Ok(page) => Ok(page),
        Err(Error::Failed(_)) if input.contains('\\') => {
            let normalized = input
                .chars()
                .filter(|character| *character != '\\')
                .collect::<String>();
            parse_html_fragment(&normalized)
        }
        Err(error) => Err(error),
    }
}

fn parse_html_fragment(input: &str) -> Result<ReaderPage, Error> {
    if !input.contains('<') {
        return Err(Error::IpBanned(input.to_owned()));
    }
    let image_url = regex!(r#"<img[^>]*src="([^"]+)" style"#)
        .captures(input)
        .map(|captures| decode_entities(&captures[1]))
        .ok_or_else(|| Error::failed("reader page image URL is missing"))?;
    let skip_hath_key = regex!(r#"onclick="return nl\('([^)]+)'\)"#)
        .captures(input)
        .map(|captures| captures[1].to_owned());
    let original_image_url = regex!(r#"<a href="([^"]+/fullimg/[^"]+)">"#)
        .captures(input)
        .map(|captures| decode_entities(&captures[1]));
    let show_key = regex!(r#"var showkey="([0-9a-z]+)";"#)
        .captures(input)
        .map(|captures| captures[1].to_owned());

    Ok(ReaderPage {
        image_url,
        skip_hath_key,
        original_image_url,
        show_key,
    })
}

fn decode_entities(raw: &str) -> String {
    const ENTITIES: [(&str, &str); 7] = [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#039;", "'"),
        ("&nbsp;", " "),
        ("&times;", "×"),
    ];
    let mut decoded = Cow::Borrowed(raw);
    for (entity, replacement) in ENTITIES {
        if decoded.contains(entity) {
            decoded = Cow::Owned(decoded.replace(entity, replacement));
        }
    }
    decoded.into_owned()
}

#[cfg(test)]
mod tests {
    use ehviewer_domain::contracts::ReaderPage;

    use super::{decode_entities, parse};
    use crate::Error;

    const FULL_PAGE: &str = include_str!("../../test_data/reader_page.html");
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

        let minimal =
            parse("<!doctype html><html><body><img src=\"minimal.jpg\" style=\"width:1px\"></body></html>")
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
            Err(Error::failed("reader page image URL is missing"))
        );
    }
}
