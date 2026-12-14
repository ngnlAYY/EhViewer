use super::*;

#[test]
fn budgets_and_image_accounting_bound_memory() {
    for (heap, ram, expected) in [
        (256 * 1024 * 1024, 8 * 1024 * 1024 * 1024, 64 * 1024 * 1024),
        (128 * 1024 * 1024, 4 * 1024 * 1024 * 1024, 32 * 1024 * 1024),
        (256 * 1024 * 1024, 128 * 1024 * 1024, 16 * 1024 * 1024),
        (i64::MAX, i64::MAX, 128 * 1024 * 1024),
        (256 * 1024 * 1024, 0, 64 * 1024 * 1024),
        (256 * 1024 * 1024, -1, 64 * 1024 * 1024),
        (0, 1, 1),
        (-1, -1, 1),
    ] {
        assert_eq!(
            memory_budget(heap, ram),
            MemoryBudget {
                cache_size: expected,
                decode_concurrency: 2,
                decode_attempts: 2
            }
        );
    }
    assert_eq!(image_entry_size(i64::MAX, 64).unwrap(), 64);
    assert_eq!(image_entry_size(i64::MIN, 64).unwrap(), 1);
    assert_eq!(image_entry_size(42, 64).unwrap(), 42);
    assert!(image_entry_size(0, 0).is_err());
}

#[test]
fn all_page_transitions_and_repeated_notifications() {
    let states = [
        PageState::None,
        PageState::Downloading,
        PageState::Finished,
        PageState::Failed,
    ];
    for old in states {
        for new in states {
            let done = |state| matches!(state, PageState::Finished | PageState::Failed);
            let PageTransition {
                finished,
                downloaded,
                notification,
                completion,
            } = page_transition(
                2,
                1 + i32::from(old == PageState::Finished),
                1 + i32::from(done(old)),
                old,
                new,
            )
            .unwrap();
            assert_eq!(finished, 1 + i32::from(new == PageState::Finished));
            assert_eq!(downloaded, 1 + i32::from(done(new)));
            assert_eq!(
                notification,
                match new {
                    PageState::Finished => PageNotification::Success,
                    PageState::Failed => PageNotification::Failure,
                    _ => PageNotification::None,
                }
            );
            assert_eq!(
                completion,
                match new {
                    PageState::Finished => PageCompletion::Archive,
                    PageState::Failed => PageCompletion::Failure,
                    _ => PageCompletion::None,
                }
            );
        }
    }
    for (pages, finished, downloaded, old_state, new_state) in [
        (0, 0, 0, PageState::None, PageState::None),
        (1, -1, 0, PageState::None, PageState::None),
        (1, 1, 0, PageState::None, PageState::None),
        (1, 0, 2, PageState::None, PageState::None),
        (1, 0, 0, PageState::Finished, PageState::None),
        (1, 1, 1, PageState::None, PageState::Finished),
    ] {
        assert!(page_transition(pages, finished, downloaded, old_state, new_state).is_err());
    }
}

#[test]
fn quota_placeholders_and_speed_levels() {
    for url in [
        "https://ehgt.org/g/509.gif",
        "https://ehgt.org/g/509s.gif",
        "https://exhentai.org/img/509.gif",
        "https://exhentai.org/img/509s.gif",
    ] {
        assert!(is_quota_placeholder(url));
    }
    for url in [
        "http://ehgt.org/g/509.gif",
        "https://ehgt.org/g/509.gif?x",
        "https://ehgt.org/g/509.GIF",
    ] {
        assert!(!is_quota_placeholder(url));
    }
    for (level, expected) in [
        (3, 0),
        (0, 1),
        (-1, 1),
        (-2, 0),
        (4, 16),
        (30, 1_073_741_824),
        (31, i32::MAX),
        (i32::MIN, 0),
        (i32::MAX, i32::MAX),
    ] {
        assert_eq!(speed_kib_per_second(level), expected);
    }
}
