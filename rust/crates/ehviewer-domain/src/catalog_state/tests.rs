use super::*;

fn text(s: &str) -> String {
    s.to_string()
}
fn state() -> Navigation {
    Navigation {
        previous: Some(text("p")),
        next: Some(text("n")),
        seek: Some(text("s")),
        range: 23,
    }
}

#[test]
fn page_replaces_only_the_seek_value() {
    let before = Navigation {
        seek: None,
        ..state()
    };
    assert_eq!(
        before.apply(&Action::Page(i32::MIN)),
        Navigation {
            seek: Some(text("2147483647")),
            ..before
        }
    );
}

#[test]
fn cursor_range_date_and_page_own_their_fields() {
    let prior = state();
    let index = |cursor, forward| Action::Index { cursor, forward };
    assert_eq!(
        prior.apply(&index(Some(text("")), false)),
        Navigation {
            previous: Some(text("")),
            ..Navigation::default()
        }
    );
    assert_eq!(
        prior.apply(&index(Some(text("")), true)),
        Navigation {
            next: Some(text("")),
            ..Navigation::default()
        }
    );
    assert_eq!(prior.apply(&index(None, true)), Navigation::default());
    assert_eq!(
        prior.apply(&Action::Range(i32::MIN)),
        Navigation {
            range: i32::MIN,
            ..Navigation::default()
        }
    );
    let date = text("2026-10-29");
    assert_eq!(
        prior.apply(&Action::Seek(date.clone())),
        Navigation {
            next: Some(text("2")),
            seek: Some(date),
            ..Navigation::default()
        }
    );
    for (page, seek) in [
        (1, None),
        (2, Some(text("1"))),
        (0, Some(text("-1"))),
        (i32::MIN, Some(text("2147483647"))),
        (i32::MAX, Some(text("2147483646"))),
    ] {
        assert_eq!(
            prior.apply(&Action::Page(page)),
            Navigation {
                seek,
                ..prior.clone()
            }
        );
    }
}

#[test]
fn saved_progress_uses_the_text_after_the_last_at_sign() {
    let prior = state();
    for (name, suffix) in [
        ("name", None),
        ("x@", None),
        ("@12", Some(text("12"))),
        ("x@12@3", Some(text("3"))),
        ("", None),
    ] {
        assert_eq!(
            prior.apply(&Action::SavedProgress(text(name))),
            Navigation {
                next: suffix,
                ..prior.clone()
            }
        );
    }
    assert_eq!(
        prior
            .apply(&Action::SavedProgress("中@😀".to_string()))
            .next,
        Some("😀".to_string())
    );
}

#[test]
fn toplist_pages_are_one_through_two_hundred() {
    assert_eq!(TOPLIST_PAGES, 200);
    for page in [-1, 0, i32::MIN, 201, i32::MAX] {
        assert!(!valid_toplist_page(page));
    }
    for page in [1, 2, 199, 200] {
        assert!(valid_toplist_page(page));
    }
}

#[test]
fn toggling_flips_one_bit_and_wraps_signed_values() {
    assert_eq!(toggle(-1, 512), -513);
    assert_eq!(toggle(0, 4), 4);
    assert_eq!(toggle(4, 4), 0);
}

#[test]
fn rating_index_and_value_convert_with_wrapping_arithmetic() {
    for (rating, index) in [(-1, 0), (0, 0), (1, 0), (5, 4), (i32::MIN, i32::MAX)] {
        assert_eq!(rating_index(rating), index);
    }
    for (index, rating) in [(0, 0), (1, 2), (i32::MAX, i32::MIN)] {
        assert_eq!(rating_value(index), rating);
    }
}

#[test]
fn page_counts_clamp_to_their_ranges() {
    for value in [i32::MIN, -1, 0, 1, 1000, 1001, i32::MAX] {
        assert_eq!(minimum_pages(value), value.clamp(0, 1000));
    }
    for value in [i32::MIN, -1, 0, 1, 2000, 2001, i32::MAX] {
        assert_eq!(maximum_pages(value), value.clamp(0, 2000));
    }
}

#[test]
fn page_ranges_are_checked_against_half_the_maximum_and_twenty_pages() {
    use PageRangeError::{MaximumTooSmall, MinimumTooLarge};
    for (minimum, maximum, error) in [
        (1000, 0, None),
        (0, 9, Some(MaximumTooSmall)),
        (0, 10, None),
        (1, 20, Some(MinimumTooLarge)),
        (1, 21, None),
        (20, 40, None),
        (21, 40, Some(MinimumTooLarge)),
        (0, -1, Some(MaximumTooSmall)),
    ] {
        assert_eq!(page_range_error(minimum, maximum), error);
    }
}

#[test]
fn toplist_neighbors_stop_at_the_first_and_last_page() {
    for page in [-1, 0, 1, 2, 199, 200, 201, i32::MIN, i32::MAX] {
        let previous = page.wrapping_sub(1);
        let next = page.wrapping_add(1);
        assert_eq!(
            toplist_neighbors(page),
            Neighbors {
                previous: (previous > 0).then_some(previous),
                next: (next <= 200).then_some(next),
            }
        );
        assert_eq!(display_page(page), next);
    }
    assert_eq!(
        toplist_neighbors(1),
        Neighbors {
            previous: None,
            next: Some(2)
        }
    );
}

#[test]
fn a_date_jump_offers_the_sites_first_day_to_yesterday_in_utc() {
    // 2026-12-16T13:30:00Z.
    let days = seek_days(1_797_427_800_000);
    assert_eq!(*days.start(), FIRST_DAY);
    // 2026-12-15T00:00:00Z.
    assert_eq!(*days.end(), 1_797_292_800_000);
    // Just past midnight the day before is still the last.
    assert_eq!(*seek_days(1_797_379_200_001).end(), 1_797_292_800_000);
    assert_eq!(FIRST_DAY % 86_400_000, 0);
}
