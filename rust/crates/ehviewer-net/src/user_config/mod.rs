//! Pure parsing for favorite-category names on the remote user-config page.
//!
//! The grammar is narrow: only the exact double-quoted `type`, `name` and
//! `value` attribute sequence is recognized. Each failed entity decode is
//! dropped independently, and an empty or partial list is still a successful
//! result.

use ehviewer_domain::contracts::FavoriteCategories;

use crate::text::unescape;

/// Extracts successfully decoded favorite-category names in source order.
///
/// Missing matches, malformed entities, duplicate indexes, and fewer than ten
/// decoded values are partial successes. The caller decides whether the result can be applied.
#[must_use]
pub fn parse(input: &str) -> FavoriteCategories {
    let names = regex!(r#"<input type="text" name="favorite_\d" value="([^"]+)""#)
        .captures_iter(input)
        .filter_map(|captures| {
            unescape(&captures[1])
                .ok()
                .map(std::borrow::Cow::into_owned)
        })
        .collect();
    FavoriteCategories { names }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_ten_names_and_supported_entities_from_offline_html() {
        let categories = parse(include_str!("../../test_data/user_config.html"));
        assert_eq!(
            categories.names,
            [
                "Favorites 0",
                "Sci & Tech",
                "Space Name",
                "2 × 3",
                "日本語",
                "Category 5",
                "Category 6",
                "Category 7",
                "Category 8",
                "★ Category 9",
            ]
        );
    }

    #[test]
    fn keeps_strict_shape_source_order_duplicates_and_whitespace() {
        let input = concat!(
            r#"<input type="text" name="favorite_2" value="  first  ">"#,
            r#"<input type="text" name="favorite_2" value="second">"#,
            r#"<input name="favorite_3" type="text" value="wrong order">"#,
            r#"<input type='text' name='favorite_4' value='single quotes'>"#,
            r#"<input type="text" name="favorite_10" value="two digits">"#,
            r#"<input type="text" name="favorite_٥" value="non-ASCII digit">"#,
            r#"<input type="text" name="favorite_5" class="x" value="extra attribute">"#,
            r#"<input type="text" name="favorite_6" value="">"#,
        );
        assert_eq!(parse(input).names, ["  first  ", "second"]);
    }

    #[test]
    fn drops_only_invalid_entity_values_and_accepts_empty_or_partial_results() {
        let input = concat!(
            r#"<input type="text" name="favorite_0" value="before">"#,
            r#"<input type="text" name="favorite_1" value="bad &unknown; entity">"#,
            r#"<input type="text" name="favorite_2" value="after &amp; valid">"#,
        );
        assert_eq!(parse(input).names, ["before", "after & valid"]);
        assert_eq!(parse("").names, Vec::<String>::new());
        assert_eq!(parse("not html").names, Vec::<String>::new());
    }
}
