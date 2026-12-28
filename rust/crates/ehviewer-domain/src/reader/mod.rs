//! Reader-page scheduling and image-fetch decisions.
//!
//! The caller provides the page states, the previously requested page and one
//! reader command; this module validates them and emits ordered actions.
//! [`fetch`] is the event-driven image-fetch control flow.

pub mod fetch;

use std::fmt;

/// Maximum page count of a reader snapshot, which keeps the page arithmetic
/// within `i32`.
pub const MAX_READER_PAGE_COUNT: usize = 100_000;

/// Maximum prefetch distance, which keeps the page arithmetic within `i32`.
pub const MAX_READER_PREFETCH_PAGE_COUNT: u32 = 1_024;

/// How many times as far a page behind the direction of reading counts as a
/// page ahead.
const BEHIND_WEIGHT: usize = 2;

/// How soon a reader needs a page: less is sooner, and of two pages needed
/// alike the one ahead. A page behind the direction of reading counts as twice
/// as far as a page ahead: the reader is moving away from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PageNeed {
    distance: usize,
    behind: bool,
}

impl PageNeed {
    /// The need of a page `pages` pages away, `behind` the direction of
    /// reading or ahead in it.
    #[must_use]
    pub const fn new(pages: usize, behind: bool) -> Self {
        let distance = if behind {
            pages.saturating_mul(BEHIND_WEIGHT)
        } else {
            pages
        };
        Self { distance, behind }
    }

    /// The need of page `index` for a reader on page `shown` that reads
    /// `forward` or backward.
    #[must_use]
    pub const fn between(index: usize, shown: usize, forward: bool) -> Self {
        let behind = index != shown && (index > shown) != forward;
        Self::new(index.abs_diff(shown), behind)
    }

    /// Whether the page lies in a window of `ahead` pages ahead of the reader
    /// and half as many behind.
    #[must_use]
    pub const fn within(self, ahead: usize) -> bool {
        self.distance <= ahead
    }
}

/// Status of one reader page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderPageState {
    /// No request is active and the page may be prefetched.
    Queued,
    /// The page source is loading or decoding.
    Loading,
    /// The decoded page is ready for display.
    Ready,
    /// The previous request failed and the page may be prefetched again.
    Error,
}

/// The input of one scheduling decision, besides the page states, which the
/// planner reads one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReaderScheduleSnapshot {
    /// The number of pages.
    pub page_count: usize,
    /// Most recently requested index, or `None` before the first request.
    pub previous_index: Option<u32>,
}

/// One reader command applied to a [`ReaderScheduleSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderScheduleCommand {
    /// Displays or fetches one page and schedules directional prefetching.
    Request {
        /// Zero-based page selected by the reader.
        index: u32,
        /// Whether a decoded image for this page is in the memory cache.
        cached: bool,
        /// Number of adjacent pages considered for directional prefetching.
        prefetch_page_count: u32,
    },
    /// Clears one failed/cached page and requests it with explicit retry options.
    Retry {
        /// Zero-based page selected by the reader.
        index: u32,
        /// Whether the retry must request the original-resolution image.
        original_image: bool,
    },
    /// Clears every cached image and resets every page state.
    Restart,
}

/// One ordered action produced by the reader scheduler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderScheduleAction {
    /// Records the current request index for the next direction decision.
    SetPrevious {
        /// Zero-based page index.
        index: u32,
    },
    /// Resets one page status to queued.
    ResetOne {
        /// Zero-based page index.
        index: u32,
    },
    /// Displays the decoded image leased from the memory cache.
    UseCached {
        /// Zero-based page index.
        index: u32,
    },
    /// Resets every page status to queued.
    ResetAll,
    /// Removes one decoded image from the memory cache.
    RemoveCache {
        /// Zero-based page index.
        index: u32,
    },
    /// Evicts every decoded image from the memory cache.
    ClearCache,
    /// Starts one page source request.
    Fetch {
        /// Zero-based page index.
        index: u32,
        /// Whether the platform request must bypass a previous failure/cache entry.
        force: bool,
        /// Whether the platform request must use the original-resolution image.
        original_image: bool,
    },
    /// Prefetches eligible page sources within the request bounds.
    Prefetch {
        /// Eligible page indices in navigation order.
        pages: Vec<u32>,
        /// Inclusive lower bound of the prefetch window.
        bounds_start: i32,
        /// Inclusive upper bound of the prefetch window.
        bounds_end: i32,
    },
}

/// Effects of one reader command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderSchedulePlan {
    /// Actions to apply exactly once and in this order.
    pub actions: Vec<ReaderScheduleAction>,
}

/// Structural reason that a reader snapshot or command cannot be planned safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderScheduleError {
    /// A reader snapshot contained no pages.
    EmptyPages,
    /// A reader snapshot exceeded the supported page-count bound.
    TooManyPages {
        /// Page count supplied.
        actual: usize,
        /// Maximum accepted page count.
        maximum: usize,
    },
    /// The previous-page index was outside the snapshot.
    PreviousIndexOutOfBounds {
        /// Invalid previous-page index.
        index: u32,
        /// Number of pages in the snapshot.
        page_count: usize,
    },
    /// The command page index was outside the snapshot.
    PageIndexOutOfBounds {
        /// Invalid command page index.
        index: u32,
        /// Number of pages in the snapshot.
        page_count: usize,
    },
    /// The requested prefetch distance exceeded [`MAX_READER_PREFETCH_PAGE_COUNT`].
    PrefetchPageCountTooLarge {
        /// Prefetch distance supplied.
        actual: u32,
        /// Maximum accepted prefetch distance.
        maximum: u32,
    },
}

impl fmt::Display for ReaderScheduleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPages => {
                formatter.write_str("reader snapshot must contain at least one page")
            }
            Self::TooManyPages { actual, maximum } => write!(
                formatter,
                "reader snapshot contains {actual} pages, exceeding the limit of {maximum}"
            ),
            Self::PreviousIndexOutOfBounds { index, page_count } => write!(
                formatter,
                "previous reader index {index} is outside {page_count} pages"
            ),
            Self::PageIndexOutOfBounds { index, page_count } => write!(
                formatter,
                "reader command index {index} is outside {page_count} pages"
            ),
            Self::PrefetchPageCountTooLarge { actual, maximum } => write!(
                formatter,
                "reader prefetch count {actual} exceeds the limit of {maximum}"
            ),
        }
    }
}

impl std::error::Error for ReaderScheduleError {}

/// Validates and plans one reader command without performing effects.
///
/// Request plans record the new previous index before displaying or fetching
/// the page, then emit one prefetch action even when its page list is empty.
/// Retry and restart deliberately preserve the previous index. `state_of` gives
/// the state of the page at a zero-based index below the page count; only the
/// prefetch candidates of a request are asked, so a decision costs the window,
/// not the gallery.
///
/// # Errors
///
/// Returns [`ReaderScheduleError`] when the page list is empty or too large, when
/// an index is outside the snapshot, or when the prefetch distance exceeds
/// [`MAX_READER_PREFETCH_PAGE_COUNT`].
pub fn plan_reader_schedule(
    snapshot: &ReaderScheduleSnapshot,
    command: ReaderScheduleCommand,
    state_of: impl Fn(usize) -> ReaderPageState,
) -> Result<ReaderSchedulePlan, ReaderScheduleError> {
    validate_snapshot(snapshot)?;

    match command {
        ReaderScheduleCommand::Request {
            index,
            cached,
            prefetch_page_count,
        } => plan_request(snapshot, index, cached, prefetch_page_count, &state_of),
        ReaderScheduleCommand::Retry {
            index,
            original_image,
        } => {
            validate_page_index(index, snapshot.page_count)?;
            Ok(ReaderSchedulePlan {
                actions: vec![
                    ReaderScheduleAction::ResetOne { index },
                    ReaderScheduleAction::RemoveCache { index },
                    ReaderScheduleAction::Fetch {
                        index,
                        force: true,
                        original_image,
                    },
                ],
            })
        }
        ReaderScheduleCommand::Restart => Ok(ReaderSchedulePlan {
            actions: vec![
                ReaderScheduleAction::ClearCache,
                ReaderScheduleAction::ResetAll,
            ],
        }),
    }
}

fn validate_snapshot(snapshot: &ReaderScheduleSnapshot) -> Result<(), ReaderScheduleError> {
    let page_count = snapshot.page_count;
    if page_count == 0 {
        return Err(ReaderScheduleError::EmptyPages);
    }
    if page_count > MAX_READER_PAGE_COUNT {
        return Err(ReaderScheduleError::TooManyPages {
            actual: page_count,
            maximum: MAX_READER_PAGE_COUNT,
        });
    }
    if let Some(index) = snapshot.previous_index {
        validate_page_index(index, page_count)
            .map_err(|_| ReaderScheduleError::PreviousIndexOutOfBounds { index, page_count })?;
    }
    Ok(())
}

fn validate_page_index(index: u32, page_count: usize) -> Result<(), ReaderScheduleError> {
    let index_in_bounds = usize::try_from(index).is_ok_and(|value| value < page_count);
    if index_in_bounds {
        Ok(())
    } else {
        Err(ReaderScheduleError::PageIndexOutOfBounds { index, page_count })
    }
}

fn plan_request(
    snapshot: &ReaderScheduleSnapshot,
    index: u32,
    cached: bool,
    prefetch_page_count: u32,
    state_of: &impl Fn(usize) -> ReaderPageState,
) -> Result<ReaderSchedulePlan, ReaderScheduleError> {
    validate_page_index(index, snapshot.page_count)?;
    if prefetch_page_count > MAX_READER_PREFETCH_PAGE_COUNT {
        return Err(ReaderScheduleError::PrefetchPageCountTooLarge {
            actual: prefetch_page_count,
            maximum: MAX_READER_PREFETCH_PAGE_COUNT,
        });
    }

    let forward = snapshot
        .previous_index
        .is_none_or(|previous_index| index >= previous_index);
    let (pages, bounds_start, bounds_end) =
        prefetch_plan(snapshot, index, prefetch_page_count, forward, state_of);
    let mut actions = Vec::with_capacity(if cached { 3 } else { 4 });
    actions.push(ReaderScheduleAction::SetPrevious { index });
    if cached {
        actions.push(ReaderScheduleAction::UseCached { index });
    } else {
        actions.push(ReaderScheduleAction::ResetOne { index });
        actions.push(ReaderScheduleAction::Fetch {
            index,
            force: false,
            original_image: false,
        });
    }
    actions.push(ReaderScheduleAction::Prefetch {
        pages,
        bounds_start,
        bounds_end,
    });
    Ok(ReaderSchedulePlan { actions })
}

fn prefetch_plan(
    snapshot: &ReaderScheduleSnapshot,
    index: u32,
    prefetch_page_count: u32,
    forward: bool,
    state_of: &impl Fn(usize) -> ReaderPageState,
) -> (Vec<u32>, i32, i32) {
    let index = i32::try_from(index).expect("validated reader index fits i32");
    let prefetch = i32::try_from(prefetch_page_count).expect("validated prefetch count fits i32");
    let last_page = i32::try_from(snapshot.page_count - 1).expect("validated page count fits i32");

    if forward {
        let first = index + 1;
        let last = (index + prefetch).min(last_page);
        let pages = if first <= last {
            (first..=last)
                .filter_map(|candidate| prefetch_candidate(state_of, candidate))
                .collect()
        } else {
            Vec::new()
        };
        (pages, first - 5, last + 5)
    } else {
        let first = index - 1;
        let last = (index - prefetch).max(0);
        let pages = if first >= last {
            (last..=first)
                .rev()
                .filter_map(|candidate| prefetch_candidate(state_of, candidate))
                .collect()
        } else {
            Vec::new()
        };
        (pages, last - 5, first + 5)
    }
}

fn prefetch_candidate(state_of: &impl Fn(usize) -> ReaderPageState, candidate: i32) -> Option<u32> {
    let candidate = u32::try_from(candidate).expect("prefetch candidate is non-negative");
    let offset = usize::try_from(candidate).expect("prefetch candidate fits usize");
    matches!(
        state_of(offset),
        ReaderPageState::Queued | ReaderPageState::Error
    )
    .then_some(candidate)
}

#[cfg(test)]
mod tests;
