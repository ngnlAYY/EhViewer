//! Detail-page preview paging over integer positions.
//!
//! The detail page shows previews in pages of a fixed size. Positions,
//! keys and counts are 32-bit integers and arithmetic wraps on overflow.

use std::collections::HashSet;
use std::fmt;

/// Which load a window serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// The first load, or a reload.
    Refresh,
    /// Load the positions before the key.
    Prepend,
    /// Load the positions from the key on.
    Append,
}

/// The page size is zero while an uncached position needs its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroPageSize;

impl fmt::Display for ZeroPageSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the preview page size is zero")
    }
}

impl std::error::Error for ZeroPageSize {}

/// The refresh key: the anchor moved back by half the initial load, not
/// below zero; `None` without an anchor.
#[must_use]
pub fn refresh_key(anchor: Option<i32>, initial_load_size: i32) -> Option<i32> {
    anchor.map(|anchor| anchor.wrapping_sub(initial_load_size / 2).max(0))
}

/// One load window, its keys and placeholder counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// First requested position.
    pub start: i32,
    /// Last requested position; the window is empty when it precedes `start`.
    pub end: i32,
    /// Previous key, absent at the first position or for an empty window.
    pub previous: Option<i32>,
    /// Next key, absent when `end` is the final position.
    pub next: Option<i32>,
    /// Placeholders before the window.
    pub items_before: i32,
    /// Placeholders after the window.
    pub items_after: i32,
}

/// Plans one load: its offset and limit, the end clamped to the last
/// position, the keys and the placeholder counts. A refresh past the end
/// starts one load before it; a prepend closer to the start than the load
/// size loads just the positions before the key.
#[must_use]
pub fn window(load: Load, key: i32, load_size: i32, item_count: i32) -> Window {
    let (start, limit) = match load {
        Load::Refresh if key >= item_count => {
            (item_count.wrapping_sub(load_size).max(0), load_size)
        }
        Load::Refresh | Load::Append => (key, load_size),
        Load::Prepend if key < load_size => (0, key),
        Load::Prepend => (key.wrapping_sub(load_size), load_size),
    };
    let last = item_count.wrapping_sub(1);
    let end = start.wrapping_add(limit).wrapping_sub(1).min(last);
    Window {
        start,
        end,
        previous: (start > 0 && start <= end).then_some(start),
        next: (end != last).then(|| end.wrapping_add(1)),
        items_before: start,
        items_after: item_count.wrapping_sub(end).wrapping_sub(1),
    }
}

/// The distinct preview pages of the positions `start` through `end` that
/// `cached` does not hold, in first-seen order. A position's page is the
/// position divided by `page_size`, truncating toward zero.
///
/// # Errors
/// A zero `page_size` once an uncached position needs its page.
pub fn missing_pages(
    page_size: i32,
    start: i32,
    end: i32,
    cached: impl Fn(i32) -> bool,
) -> Result<Vec<i32>, ZeroPageSize> {
    let mut seen = HashSet::new();
    let mut pages = Vec::new();
    for position in (start..=end).filter(|position| !cached(*position)) {
        if page_size == 0 {
            return Err(ZeroPageSize);
        }
        let page = position.wrapping_div(page_size);
        if seen.insert(page) {
            pages.push(page);
        }
    }
    Ok(pages)
}

#[cfg(test)]
mod tests;
