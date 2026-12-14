//! The prefetch windows of the lists and the preview grid.
//!
//! While an item shows, the items `distance` before and after it are loaded
//! into the caches.

/// The distance in the list with details.
pub const DETAIL_LIST_DISTANCE: usize = 5;

/// The distance in the list of thumbnails.
pub const THUMB_LIST_DISTANCE: usize = 10;

/// The distance in the preview grid of standalone previews.
pub const PREVIEW_DISTANCE: usize = 6;

/// The distance in the preview grid of sprite previews.
pub const SPRITE_PREVIEW_DISTANCE: usize = 20;

/// The distance in the preview grid.
#[must_use]
pub const fn preview_distance(sprites: bool) -> usize {
    if sprites {
        SPRITE_PREVIEW_DISTANCE
    } else {
        PREVIEW_DISTANCE
    }
}

/// The items to load while `index` shows in a list of `count` items: the one
/// `distance` before it, at least the first, and the one `distance` after it,
/// at most the last. Both are `None` in an empty list.
#[must_use]
pub fn around(index: usize, distance: usize, count: usize) -> [Option<usize>; 2] {
    let Some(last) = count.checked_sub(1) else {
        return [None, None];
    };
    [
        Some(index.saturating_sub(distance)),
        Some(index.saturating_add(distance).min(last)),
    ]
}

#[cfg(test)]
mod tests;
