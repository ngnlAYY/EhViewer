//! Preview pagination and sparse page-token updates.
//!
//! A gallery's preview pages list thumbnails in order; each preview carries the
//! page token needed to open that page. This module decides which preview page
//! holds an image and which previews of a fetched page update the token map.

use crate::InvalidInput;

/// One preview of a fetched page: its signed page position and token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewToken {
    /// Signed page position, including negative values.
    pub position: i32,
    /// Page token; empty entries leave existing map rows unchanged.
    pub p_token: String,
}

/// The effect of one fetched preview page on the page-token map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageUpdate {
    /// Zero on an empty first page; otherwise the signed quotient of the
    /// first position and the page index.
    pub preview_per_page: i32,
    /// Strictly increasing indices of nonempty tokens, retaining duplicates.
    pub updates: Vec<usize>,
}

/// The preview page that holds an image.
///
/// `index` is the signed image index; a non-positive `preview_per_page` means
/// page zero.
#[must_use]
pub fn preview_page(index: i32, preview_per_page: i32) -> i32 {
    if preview_per_page > 0 {
        index / preview_per_page
    } else {
        0
    }
}

/// Plans one completed preview response, regardless of response age, without
/// reading the current map.
///
/// `preview_index` is the requested preview page, not an image index;
/// `previews` are in source order, including duplicates and empty tokens.
///
/// # Errors
/// Returns [`InvalidInput`] when a nonzero preview page is empty.
pub fn apply_page(
    preview_index: i32,
    previews: &[PreviewToken],
) -> Result<PageUpdate, InvalidInput> {
    let preview_per_page = if preview_index == 0 {
        i32::try_from(previews.len()).unwrap_or(i32::MAX)
    } else {
        let first = previews.first().ok_or(InvalidInput)?;
        // Signed division wraps MIN / -1 rather than panicking.
        first.position.wrapping_div(preview_index)
    };
    Ok(PageUpdate {
        preview_per_page,
        updates: previews
            .iter()
            .enumerate()
            .filter_map(|(index, row)| (!row.p_token.is_empty()).then_some(index))
            .collect(),
    })
}

#[cfg(test)]
mod tests;
