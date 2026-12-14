//! Reader-page scheduling and image-fetch decisions.
//!
//! The caller provides the current page states, previous visible page, cache hit
//! and one reader command. This module validates that snapshot and emits ordered
//! actions. [`fetch`] separately owns the event-driven image-fetch control flow.
//! Neither path owns image objects, flows, locks, network requests, URLs, tokens,
//! archive handles or cache storage.

pub mod fetch;

use std::fmt;

/// Maximum page count of a reader snapshot, which keeps the page arithmetic
/// within `i32`.
pub const MAX_READER_PAGE_COUNT: usize = 100_000;

/// Maximum prefetch distance, which keeps the page arithmetic within `i32`.
pub const MAX_READER_PREFETCH_PAGE_COUNT: u32 = 1_024;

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

/// Complete platform-independent input needed for one scheduling decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderScheduleSnapshot {
    /// Page states in stable zero-based index order.
    pub page_states: Vec<ReaderPageState>,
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

/// Deterministic ordered effects for one reader scheduling command.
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
/// Request plans always record the new previous index before displaying/fetching
/// the page, then emit one prefetch action even when its page list is empty.
/// Retry and restart deliberately preserve the previous index. The returned actions
/// must be applied exactly once and in order.
///
/// # Errors
///
/// Returns [`ReaderScheduleError`] when the page list is empty or too large, when
/// an index is outside the snapshot, or when the prefetch distance exceeds
/// [`MAX_READER_PREFETCH_PAGE_COUNT`].
pub fn plan_reader_schedule(
    snapshot: &ReaderScheduleSnapshot,
    command: ReaderScheduleCommand,
) -> Result<ReaderSchedulePlan, ReaderScheduleError> {
    validate_snapshot(snapshot)?;

    match command {
        ReaderScheduleCommand::Request {
            index,
            cached,
            prefetch_page_count,
        } => plan_request(snapshot, index, cached, prefetch_page_count),
        ReaderScheduleCommand::Retry {
            index,
            original_image,
        } => {
            validate_page_index(index, snapshot.page_states.len())?;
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
    let page_count = snapshot.page_states.len();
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
) -> Result<ReaderSchedulePlan, ReaderScheduleError> {
    validate_page_index(index, snapshot.page_states.len())?;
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
        prefetch_plan(snapshot, index, prefetch_page_count, forward);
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
) -> (Vec<u32>, i32, i32) {
    let index = i32::try_from(index).expect("validated reader index fits i32");
    let prefetch = i32::try_from(prefetch_page_count).expect("validated prefetch count fits i32");
    let last_page =
        i32::try_from(snapshot.page_states.len() - 1).expect("validated page count fits i32");

    if forward {
        let first = index + 1;
        let last = (index + prefetch).min(last_page);
        let pages = if first <= last {
            (first..=last)
                .filter_map(|candidate| prefetch_candidate(snapshot, candidate))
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
                .filter_map(|candidate| prefetch_candidate(snapshot, candidate))
                .collect()
        } else {
            Vec::new()
        };
        (pages, last - 5, first + 5)
    }
}

fn prefetch_candidate(snapshot: &ReaderScheduleSnapshot, candidate: i32) -> Option<u32> {
    let candidate = u32::try_from(candidate).expect("prefetch candidate is non-negative");
    let offset = usize::try_from(candidate).expect("prefetch candidate fits usize");
    matches!(
        snapshot.page_states[offset],
        ReaderPageState::Queued | ReaderPageState::Error
    )
    .then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_READER_PAGE_COUNT, MAX_READER_PREFETCH_PAGE_COUNT, ReaderPageState,
        ReaderScheduleAction, ReaderScheduleCommand, ReaderScheduleError, ReaderScheduleSnapshot,
        plan_reader_schedule,
    };

    #[test]
    fn forward_cache_miss_preserves_action_order_and_filters_prefetch_states() {
        let snapshot = snapshot(
            &[
                ReaderPageState::Ready,
                ReaderPageState::Ready,
                ReaderPageState::Loading,
                ReaderPageState::Queued,
                ReaderPageState::Error,
                ReaderPageState::Ready,
                ReaderPageState::Queued,
            ],
            Some(1),
        );

        let plan = plan_reader_schedule(
            &snapshot,
            ReaderScheduleCommand::Request {
                index: 2,
                cached: false,
                prefetch_page_count: 3,
            },
        )
        .expect("forward request should plan");

        assert_eq!(
            plan.actions,
            vec![
                ReaderScheduleAction::SetPrevious { index: 2 },
                ReaderScheduleAction::ResetOne { index: 2 },
                ReaderScheduleAction::Fetch {
                    index: 2,
                    force: false,
                    original_image: false,
                },
                ReaderScheduleAction::Prefetch {
                    pages: vec![3, 4],
                    bounds_start: -2,
                    bounds_end: 10,
                },
            ]
        );
    }

    #[test]
    fn first_request_with_cache_hit_uses_cached_image_before_prefetch() {
        let snapshot = snapshot(
            &[
                ReaderPageState::Queued,
                ReaderPageState::Ready,
                ReaderPageState::Loading,
            ],
            None,
        );

        let plan = plan_reader_schedule(
            &snapshot,
            ReaderScheduleCommand::Request {
                index: 1,
                cached: true,
                prefetch_page_count: 1,
            },
        )
        .expect("cached request should plan");

        assert_eq!(
            plan.actions,
            vec![
                ReaderScheduleAction::SetPrevious { index: 1 },
                ReaderScheduleAction::UseCached { index: 1 },
                ReaderScheduleAction::Prefetch {
                    pages: Vec::new(),
                    bounds_start: -3,
                    bounds_end: 7,
                },
            ]
        );
    }

    #[test]
    fn reverse_request_keeps_navigation_order_and_bounds() {
        let snapshot = snapshot(
            &[
                ReaderPageState::Error,
                ReaderPageState::Ready,
                ReaderPageState::Queued,
                ReaderPageState::Ready,
                ReaderPageState::Loading,
                ReaderPageState::Ready,
            ],
            Some(5),
        );

        let plan = plan_reader_schedule(
            &snapshot,
            ReaderScheduleCommand::Request {
                index: 3,
                cached: false,
                prefetch_page_count: 3,
            },
        )
        .expect("reverse request should plan");

        assert_eq!(
            plan.actions.last(),
            Some(&ReaderScheduleAction::Prefetch {
                pages: vec![2, 0],
                bounds_start: -5,
                bounds_end: 7,
            })
        );
    }

    #[test]
    fn empty_progressions_still_emit_direction_specific_prefetch_bounds() {
        let forward = plan_reader_schedule(
            &snapshot(&[ReaderPageState::Ready, ReaderPageState::Ready], Some(0)),
            ReaderScheduleCommand::Request {
                index: 1,
                cached: true,
                prefetch_page_count: 0,
            },
        )
        .expect("empty forward progression should plan");
        assert_eq!(
            forward.actions.last(),
            Some(&ReaderScheduleAction::Prefetch {
                pages: Vec::new(),
                bounds_start: -3,
                bounds_end: 6,
            })
        );

        let backward = plan_reader_schedule(
            &snapshot(&[ReaderPageState::Ready, ReaderPageState::Ready], Some(1)),
            ReaderScheduleCommand::Request {
                index: 0,
                cached: true,
                prefetch_page_count: 0,
            },
        )
        .expect("empty reverse progression should plan");
        assert_eq!(
            backward.actions.last(),
            Some(&ReaderScheduleAction::Prefetch {
                pages: Vec::new(),
                bounds_start: -5,
                bounds_end: 4,
            })
        );
    }

    #[test]
    fn retry_and_restart_preserve_the_effect_order() {
        let snapshot = snapshot(&[ReaderPageState::Error, ReaderPageState::Ready], Some(1));

        let retry = plan_reader_schedule(
            &snapshot,
            ReaderScheduleCommand::Retry {
                index: 0,
                original_image: true,
            },
        )
        .expect("retry should plan");
        assert_eq!(
            retry.actions,
            vec![
                ReaderScheduleAction::ResetOne { index: 0 },
                ReaderScheduleAction::RemoveCache { index: 0 },
                ReaderScheduleAction::Fetch {
                    index: 0,
                    force: true,
                    original_image: true,
                },
            ]
        );

        let restart = plan_reader_schedule(&snapshot, ReaderScheduleCommand::Restart)
            .expect("restart should plan");
        assert_eq!(
            restart.actions,
            vec![
                ReaderScheduleAction::ClearCache,
                ReaderScheduleAction::ResetAll,
            ]
        );
    }

    #[test]
    fn rejects_empty_oversized_and_out_of_bounds_snapshots() {
        assert_eq!(
            plan_reader_schedule(
                &ReaderScheduleSnapshot {
                    page_states: Vec::new(),
                    previous_index: None,
                },
                ReaderScheduleCommand::Restart,
            ),
            Err(ReaderScheduleError::EmptyPages)
        );

        let oversized = ReaderScheduleSnapshot {
            page_states: vec![ReaderPageState::Queued; MAX_READER_PAGE_COUNT + 1],
            previous_index: None,
        };
        assert_eq!(
            plan_reader_schedule(&oversized, ReaderScheduleCommand::Restart),
            Err(ReaderScheduleError::TooManyPages {
                actual: MAX_READER_PAGE_COUNT + 1,
                maximum: MAX_READER_PAGE_COUNT,
            })
        );

        let previous_out_of_bounds = snapshot(&[ReaderPageState::Queued], Some(1));
        assert_eq!(
            plan_reader_schedule(&previous_out_of_bounds, ReaderScheduleCommand::Restart),
            Err(ReaderScheduleError::PreviousIndexOutOfBounds {
                index: 1,
                page_count: 1,
            })
        );

        let valid = snapshot(&[ReaderPageState::Queued], None);
        assert_eq!(
            plan_reader_schedule(
                &valid,
                ReaderScheduleCommand::Retry {
                    index: 1,
                    original_image: false,
                },
            ),
            Err(ReaderScheduleError::PageIndexOutOfBounds {
                index: 1,
                page_count: 1,
            })
        );
        assert_eq!(
            plan_reader_schedule(
                &valid,
                ReaderScheduleCommand::Request {
                    index: 0,
                    cached: false,
                    prefetch_page_count: MAX_READER_PREFETCH_PAGE_COUNT + 1,
                },
            ),
            Err(ReaderScheduleError::PrefetchPageCountTooLarge {
                actual: MAX_READER_PREFETCH_PAGE_COUNT + 1,
                maximum: MAX_READER_PREFETCH_PAGE_COUNT,
            })
        );
    }

    #[test]
    fn every_error_has_a_diagnostic_and_no_source() {
        let errors = [
            ReaderScheduleError::EmptyPages,
            ReaderScheduleError::TooManyPages {
                actual: 2,
                maximum: 1,
            },
            ReaderScheduleError::PreviousIndexOutOfBounds {
                index: 2,
                page_count: 1,
            },
            ReaderScheduleError::PageIndexOutOfBounds {
                index: 3,
                page_count: 1,
            },
            ReaderScheduleError::PrefetchPageCountTooLarge {
                actual: 2,
                maximum: 1,
            },
        ];

        for error in errors {
            assert!(!error.to_string().is_empty());
            assert!(std::error::Error::source(&error).is_none());
        }
    }

    fn snapshot(
        page_states: &[ReaderPageState],
        previous_index: Option<u32>,
    ) -> ReaderScheduleSnapshot {
        ReaderScheduleSnapshot {
            page_states: page_states.to_vec(),
            previous_index,
        }
    }
}
