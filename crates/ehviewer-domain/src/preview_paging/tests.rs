use super::*;

/// The offset a load starts at, written independently of `window`.
fn offset(load: Load, key: i32, load_size: i32, count: i32) -> i32 {
    match load {
        Load::Prepend => {
            if key < load_size {
                0
            } else {
                key.wrapping_sub(load_size)
            }
        }
        Load::Append => key,
        Load::Refresh => {
            if key >= count {
                0.max(count.wrapping_sub(load_size))
            } else {
                key
            }
        }
    }
}

fn limit(load: Load, key: i32, load_size: i32) -> i32 {
    if load == Load::Prepend && key < load_size {
        key
    } else {
        load_size
    }
}

#[test]
fn windows_match_offset_limit_keys_and_counts_for_extreme_values() {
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
    for load in [Load::Refresh, Load::Prepend, Load::Append] {
        for key in values {
            for load_size in values {
                for count in values {
                    let up = offset(load, key, load_size, count);
                    let end = up
                        .wrapping_add(limit(load, key, load_size))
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
                    assert_eq!(window(load, key, load_size, count), expected);
                }
            }
        }
    }
}

#[test]
fn ordinary_detail_pages_keep_previous_and_next_keys() {
    let refresh = window(Load::Refresh, 0, 20, 45);
    assert_eq!(
        (refresh.start, refresh.end, refresh.previous, refresh.next),
        (0, 19, None, Some(20))
    );
    assert_eq!((refresh.items_before, refresh.items_after), (0, 25));
    let append = window(Load::Append, 40, 20, 45);
    assert_eq!(
        (append.start, append.end, append.previous, append.next),
        (40, 44, Some(40), None)
    );
    let prepend = window(Load::Prepend, 5, 20, 45);
    assert_eq!((prepend.start, prepend.end, prepend.previous), (0, 4, None));
    let beyond = window(Load::Refresh, 99, 20, 45);
    assert_eq!((beyond.start, beyond.end), (25, 44));
    let empty = window(Load::Refresh, 0, 20, 0);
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
    assert_eq!(refresh_key(Some(0), 20), Some(0));
}

#[test]
fn missing_pages_are_distinct_in_first_seen_order() {
    assert_eq!(missing_pages(20, 0, 59, |_| false).unwrap(), [0, 1, 2]);
    assert_eq!(
        missing_pages(20, 0, 39, |position| position != 25 && position != 3).unwrap(),
        [0, 1]
    );
    assert_eq!(
        missing_pages(20, 15, 24, |_| true).unwrap(),
        Vec::<i32>::new()
    );
    assert_eq!(missing_pages(-3, 3, 5, |_| false).unwrap(), [-1]);
    assert_eq!(
        missing_pages(-1, i32::MIN, i32::MIN, |_| false).unwrap(),
        [i32::MIN]
    );
    assert_eq!(
        missing_pages(0, 1, 0, |_| false).unwrap(),
        Vec::<i32>::new()
    );
    assert_eq!(missing_pages(0, 0, 1, |_| true).unwrap(), Vec::<i32>::new());
    assert_eq!(missing_pages(20, 21, 23, |_| false).unwrap(), [1]);
}

#[test]
fn a_zero_page_size_fails_only_for_an_uncached_position() {
    assert_eq!(
        missing_pages(0, 0, 1, |position| position == 0),
        Err(ZeroPageSize)
    );
    assert_eq!(missing_pages(0, 0, 0, |_| false), Err(ZeroPageSize));
    assert!(!ZeroPageSize.to_string().is_empty());
}
