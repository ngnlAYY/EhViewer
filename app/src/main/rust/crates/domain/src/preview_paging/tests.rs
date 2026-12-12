use super::*;

/// The removed Kotlin helpers, kept here only as an independent oracle.
fn kotlin_offset(kind: i32, key: i32, load: i32, count: i32) -> i32 {
    match kind {
        PREPEND => {
            if key < load {
                0
            } else {
                key.wrapping_sub(load)
            }
        }
        APPEND => key,
        _ => {
            if key >= count {
                0.max(count.wrapping_sub(load))
            } else {
                key
            }
        }
    }
}

fn kotlin_limit(kind: i32, key: i32, load: i32) -> i32 {
    if kind == PREPEND && key < load {
        key
    } else {
        load
    }
}

#[test]
fn windows_match_original_offset_limit_keys_and_counts() {
    let values = [
        i32::MIN,
        -7,
        -1,
        0,
        1,
        2,
        5,
        9,
        10,
        11,
        20,
        40,
        i32::MAX - 1,
        i32::MAX,
    ];
    for kind in [REFRESH, PREPEND, APPEND] {
        for key in values {
            for load in values {
                for count in values {
                    let up = kotlin_offset(kind, key, load, count);
                    let end = up
                        .wrapping_add(kotlin_limit(kind, key, load))
                        .wrapping_sub(1)
                        .min(count.wrapping_sub(1));
                    let empty = up > end;
                    let expected = Window {
                        start: up,
                        end,
                        previous: if up <= 0 || empty { None } else { Some(up) },
                        next: if end == count.wrapping_sub(1) {
                            None
                        } else {
                            Some(end.wrapping_add(1))
                        },
                        items_before: up,
                        items_after: count.wrapping_sub(end).wrapping_sub(1),
                    };
                    assert_eq!(window(kind, key, load, count), Ok(expected));
                }
            }
        }
    }
    assert_eq!(window(3, 0, 1, 1), Err(PagingError::Input));
}

#[test]
fn ordinary_detail_pages_keep_previous_and_next_keys() {
    let refresh = window(REFRESH, 0, 20, 45).unwrap();
    assert_eq!(
        (refresh.start, refresh.end, refresh.previous, refresh.next),
        (0, 19, None, Some(20))
    );
    assert_eq!((refresh.items_before, refresh.items_after), (0, 25));
    let append = window(APPEND, 40, 20, 45).unwrap();
    assert_eq!(
        (append.start, append.end, append.previous, append.next),
        (40, 44, Some(40), None)
    );
    let prepend = window(PREPEND, 5, 20, 45).unwrap();
    assert_eq!((prepend.start, prepend.end, prepend.previous), (0, 4, None));
    let beyond = window(REFRESH, 99, 20, 45).unwrap();
    assert_eq!((beyond.start, beyond.end), (25, 44));
    let empty = window(REFRESH, 0, 20, 0).unwrap();
    assert_eq!(
        (empty.start, empty.end, empty.previous, empty.next),
        (0, -1, None, None)
    );
}

#[test]
fn refresh_key_clips_at_zero_and_wraps() {
    assert_eq!(refresh_key(None, 20), None);
    assert_eq!(refresh_key(Some(3), 20), Some(0));
    assert_eq!(refresh_key(Some(30), 20), Some(20));
    assert_eq!(refresh_key(Some(30), -21), Some(40));
    assert_eq!(refresh_key(Some(i32::MIN), 2), Some(i32::MAX));
    assert_eq!(plan(0, &[0, 0, 20]).unwrap(), [0, 0]);
    assert_eq!(plan(0, &[1, 30, 20]).unwrap(), [1, 20]);
}

#[test]
fn missing_pages_are_distinct_in_first_seen_order() {
    assert_eq!(missing_pages(20, 0, 59, &[0; 60]).unwrap(), [0, 1, 2]);
    let mut present = vec![1; 40];
    present[25] = 0;
    present[3] = 0;
    assert_eq!(missing_pages(20, 0, 39, &present).unwrap(), [0, 1]);
    assert_eq!(
        missing_pages(20, 15, 24, &[1; 10]).unwrap(),
        Vec::<i32>::new()
    );
    assert_eq!(missing_pages(-3, 3, 5, &[0, 0, 0]).unwrap(), [-1]);
    assert_eq!(
        missing_pages(-1, i32::MIN, i32::MIN, &[0]).unwrap(),
        [i32::MIN]
    );
    assert_eq!(missing_pages(0, 1, 0, &[]).unwrap(), Vec::<i32>::new());
    assert_eq!(missing_pages(0, 0, 1, &[1, 1]).unwrap(), Vec::<i32>::new());
    assert_eq!(
        missing_pages(0, 0, 1, &[1, 0]),
        Err(PagingError::DivideByZero)
    );
    assert_eq!(plan(2, &[0, 0, 0, 0]), Err(PagingError::DivideByZero));
    assert_eq!(plan(2, &[20, 21, 23, 1, 0, 0]).unwrap(), [1]);
}

#[test]
fn frame_operation_one_flattens_optional_keys() {
    assert_eq!(
        plan(1, &[APPEND, 40, 20, 45]).unwrap(),
        [40, 44, 1, 40, 0, 0, 40, 0]
    );
    assert_eq!(
        plan(1, &[REFRESH, 0, 20, 45]).unwrap(),
        [0, 19, 0, 0, 1, 20, 0, 25]
    );
}

#[test]
fn malformed_frames_fail_closed() {
    for (operation, facts) in [
        (3, vec![]),
        (0, vec![2, 0, 0]),
        (0, vec![0, 1, 0]),
        (0, vec![1, 0]),
        (1, vec![9, 0, 1, 1]),
        (1, vec![0, 0, 1]),
        (2, vec![1, 0]),
        (2, vec![1, 0, 1, 0]),
        (2, vec![1, 0, 0, 2]),
        (2, vec![1, 1, 0, 0]),
    ] {
        assert_eq!(
            plan(operation, &facts),
            Err(PagingError::Input),
            "{operation} {facts:?}"
        );
    }
    assert_eq!(plan(2, &vec![0; MAX_FACTS + 1]), Err(PagingError::Input));
    assert_eq!(
        missing_pages(
            1,
            0,
            i32::try_from(MAX_FACTS).unwrap(),
            &vec![1; MAX_FACTS + 1]
        ),
        Err(PagingError::Input)
    );
    assert_eq!(PagingError::Input.message(), "Invalid preview paging input");
    assert_eq!(PagingError::DivideByZero.message(), "/ by zero");
}
