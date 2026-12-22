use super::{normalize_query, wrap_tag_keyword};

#[test]
fn normalizes_the_ascii_whitespace_set() {
    assert_eq!(normalize_query("\u{2003} foo\t\nbar  \u{2003}"), "foo bar");
    assert_eq!(normalize_query("foo\u{2003}bar"), "foo\u{2003}bar");
}

#[test]
fn formats_plain_spaced_and_translated_tags() {
    assert_eq!(wrap_tag_keyword("artist:foo", None), "artist:foo$");
    assert_eq!(
        wrap_tag_keyword("artist:foo bar", None),
        "artist:\"foo bar$\""
    );
    assert_eq!(
        wrap_tag_keyword("artist:foo", Some(("艺术家", "示例"))),
        "艺术家：示例"
    );
}
