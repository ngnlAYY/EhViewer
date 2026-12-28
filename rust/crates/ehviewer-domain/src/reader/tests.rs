use super::{
    MAX_READER_PAGE_COUNT, MAX_READER_PREFETCH_PAGE_COUNT, PageNeed, ReaderPageState,
    ReaderScheduleAction, ReaderScheduleCommand, ReaderScheduleError, ReaderSchedulePlan,
    ReaderScheduleSnapshot, plan_reader_schedule,
};

struct Pages {
    page_states: Vec<ReaderPageState>,
    previous_index: Option<u32>,
}

fn planned(
    pages: &Pages,
    command: ReaderScheduleCommand,
) -> Result<ReaderSchedulePlan, ReaderScheduleError> {
    let snapshot = ReaderScheduleSnapshot {
        page_count: pages.page_states.len(),
        previous_index: pages.previous_index,
    };
    plan_reader_schedule(&snapshot, command, |index| pages.page_states[index])
}

#[test]
fn a_page_behind_the_reader_is_needed_as_late_as_one_twice_as_far_ahead() {
    let need = |index, forward| PageNeed::between(index, 10, forward);
    let soonest_first = [
        need(10, true),
        need(11, true),
        need(12, true),
        need(9, true),
        need(13, true),
    ];
    assert!(soonest_first.is_sorted_by(|sooner, later| sooner < later));
    assert_eq!(need(9, false), need(11, true));
    assert_eq!(need(12, false), need(8, true));
    assert_eq!(need(10, false), PageNeed::new(0, false));
    assert!(need(14, true).within(4) && need(8, true).within(4));
    assert!(!need(15, true).within(4) && !need(7, true).within(4));
}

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

    let plan = planned(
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

    let plan = planned(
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

    let plan = planned(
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
    let forward = planned(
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

    let backward = planned(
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

    let retry = planned(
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

    let restart = planned(&snapshot, ReaderScheduleCommand::Restart).expect("restart should plan");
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
        planned(
            &Pages {
                page_states: Vec::new(),
                previous_index: None,
            },
            ReaderScheduleCommand::Restart,
        ),
        Err(ReaderScheduleError::EmptyPages)
    );

    let oversized = Pages {
        page_states: vec![ReaderPageState::Queued; MAX_READER_PAGE_COUNT + 1],
        previous_index: None,
    };
    assert_eq!(
        planned(&oversized, ReaderScheduleCommand::Restart),
        Err(ReaderScheduleError::TooManyPages {
            actual: MAX_READER_PAGE_COUNT + 1,
            maximum: MAX_READER_PAGE_COUNT,
        })
    );

    let previous_out_of_bounds = snapshot(&[ReaderPageState::Queued], Some(1));
    assert_eq!(
        planned(&previous_out_of_bounds, ReaderScheduleCommand::Restart),
        Err(ReaderScheduleError::PreviousIndexOutOfBounds {
            index: 1,
            page_count: 1,
        })
    );

    let valid = snapshot(&[ReaderPageState::Queued], None);
    assert_eq!(
        planned(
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
        planned(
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
        assert_ne!(error.to_string(), "");
        assert!(std::error::Error::source(&error).is_none());
    }
}

fn snapshot(page_states: &[ReaderPageState], previous_index: Option<u32>) -> Pages {
    Pages {
        page_states: page_states.to_vec(),
        previous_index,
    }
}
