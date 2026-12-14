//! Detail-page preview paging over integer positions.
//! Android retains Paging objects, the preview cache map, HTTP concurrency and thumbnail prefetch.
use std::collections::HashSet;

/// Maximum primitive frame, including one cache-presence fact per requested position.
pub const MAX_FACTS: usize = 1024 * 1024;

/// Refresh load, fixed by V1.
pub const REFRESH: i32 = 0;
/// Prepend load, fixed by V1.
pub const PREPEND: i32 = 1;
/// Append load, fixed by V1.
pub const APPEND: i32 = 2;

/// Fixed, input-free paging failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagingError {
    /// The operation or frame shape is invalid.
    Input,
    /// A missing position met a zero page size, where Java integer division throws.
    DivideByZero,
}

impl PagingError {
    /// Sanitized boundary diagnostic; the division text matches the JVM's own message.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Input => "Invalid preview paging input",
            Self::DivideByZero => "/ by zero",
        }
    }
}

/// Clipped refresh key: `max(0, anchor - initialLoadSize / 2)` with Java Int wrapping.
#[must_use]
pub fn refresh_key(anchor: Option<i32>, initial_load_size: i32) -> Option<i32> {
    anchor.map(|anchor| anchor.wrapping_sub(initial_load_size / 2).max(0))
}

/// One load window, its Paging keys and placeholder counts.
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

/// Plans offset, limit, end clamp, keys and placeholder counts using Java Int arithmetic.
///
/// # Errors
/// Rejects an unknown load kind.
pub fn window(kind: i32, key: i32, load_size: i32, item_count: i32) -> Result<Window, PagingError> {
    let (start, limit) = match kind {
        REFRESH if key >= item_count => (item_count.wrapping_sub(load_size).max(0), load_size),
        REFRESH | APPEND => (key, load_size),
        PREPEND if key < load_size => (0, key),
        PREPEND => (key.wrapping_sub(load_size), load_size),
        _ => return Err(PagingError::Input),
    };
    let last = item_count.wrapping_sub(1);
    let end = start.wrapping_add(limit).wrapping_sub(1).min(last);
    Ok(Window {
        start,
        end,
        previous: (start > 0 && start <= end).then_some(start),
        next: (end != last).then(|| end.wrapping_add(1)),
        items_before: start,
        items_after: item_count.wrapping_sub(end).wrapping_sub(1),
    })
}

/// Distinct preview pages for uncached positions, in first-seen order.
/// `present` holds one 0/1 fact per position from `start` through `end`.
///
/// # Errors
/// Rejects a fact count that does not match the window, non-boolean facts, and a
/// zero page size once an uncached position must be divided.
pub fn missing_pages(
    page_size: i32,
    start: i32,
    end: i32,
    present: &[i32],
) -> Result<Vec<i32>, PagingError> {
    let expected = if start > end {
        0
    } else {
        i64::from(end) - i64::from(start) + 1
    };
    if usize::try_from(expected) != Ok(present.len())
        || present.len() > MAX_FACTS
        || present.iter().any(|fact| !(0..=1).contains(fact))
    {
        return Err(PagingError::Input);
    }
    let mut seen = HashSet::new();
    let mut pages = Vec::new();
    for (position, fact) in (start..=end).zip(present) {
        if *fact == 1 {
            continue;
        }
        if page_size == 0 {
            return Err(PagingError::DivideByZero);
        }
        let page = position.wrapping_div(page_size);
        if seen.insert(page) {
            pages.push(page);
        }
    }
    Ok(pages)
}

fn flag(value: Option<i32>) -> [i32; 2] {
    value.map_or([0, 0], |value| [1, value])
}

/// V1 primitive frame.
/// - 0: `[hasAnchor, anchor, initialLoadSize]` -> `[hasKey, key]`
/// - 1: `[kind, key, loadSize, itemCount]` -> `[start, end, hasPrevious, previous, hasNext, next, before, after]`
/// - 2: `[pageSize, start, end, present...]` -> distinct uncached pages
///
/// # Errors
/// Rejects unknown operations, malformed frames and division by a zero page size.
pub fn plan(operation: i32, facts: &[i32]) -> Result<Vec<i32>, PagingError> {
    if facts.len() > MAX_FACTS {
        return Err(PagingError::Input);
    }
    match (operation, facts) {
        (0, [has @ 0..=1, anchor, initial]) if *has == 1 || *anchor == 0 => {
            Ok(flag(refresh_key((*has == 1).then_some(*anchor), *initial)).to_vec())
        }
        (1, [kind, key, load_size, item_count]) => {
            let plan = window(*kind, *key, *load_size, *item_count)?;
            let [has_previous, previous] = flag(plan.previous);
            let [has_next, next] = flag(plan.next);
            Ok(vec![
                plan.start,
                plan.end,
                has_previous,
                previous,
                has_next,
                next,
                plan.items_before,
                plan.items_after,
            ])
        }
        (2, [page_size, start, end, present @ ..]) => {
            missing_pages(*page_size, *start, *end, present)
        }
        _ => Err(PagingError::Input),
    }
}

#[cfg(test)]
mod tests;
