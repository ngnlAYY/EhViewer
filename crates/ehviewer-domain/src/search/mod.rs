//! Search-query normalization and tag-keyword formatting.
//!
//! The caller owns text-field state, search history, tag suggestions and the
//! translation database. This module receives resolved strings and returns one
//! formatted value without effects.

/// Trims the query and collapses runs of ASCII whitespace (space, tab, line
/// feed, vertical tab, form feed, carriage return) to one space.
#[must_use]
pub fn normalize_query(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut in_whitespace_run = false;
    for character in input.trim().chars() {
        if matches!(
            character,
            ' ' | '\t' | '\n' | '\u{000b}' | '\u{000c}' | '\r'
        ) {
            if !in_whitespace_run {
                output.push(' ');
                in_whitespace_run = true;
            }
        } else {
            output.push(character);
            in_whitespace_run = false;
        }
    }
    output
}

/// Formats one tag keyword for remote gallery search.
///
/// `translation` is the resolved namespace and tag translation, when the
/// translated form is wanted.
#[must_use]
pub fn wrap_tag_keyword(input: &str, translation: Option<(&str, &str)>) -> String {
    if let Some((prefix, tag)) = translation {
        return format!("{prefix}：{tag}");
    }
    let (prefix, tag) = input.split_once(':').unwrap_or(("", input));
    if input.contains(' ') {
        format!("{prefix}:\"{tag}$\"")
    } else {
        format!("{input}$")
    }
}

#[cfg(test)]
mod tests {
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
}
