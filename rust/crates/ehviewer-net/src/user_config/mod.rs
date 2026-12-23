//! Pure parsing for favorite-category names on the remote user-config page.

use ehviewer_domain::contracts::FavoriteCategories;

use crate::text::unescape;

/// Extracts the favorite-category names in source order.
///
/// Only inputs with the exact double-quoted `type`, `name`, `value` attribute
/// sequence are recognized. A value whose entities do not decode is dropped
/// alone, and an empty or partial list is still a result.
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
