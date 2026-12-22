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
mod tests;
