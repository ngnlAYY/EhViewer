use ehviewer_data::clock::{Clock, LocalClock, Zone};

use super::SystemZone;

/// 2023-01-15 12:00 UTC.
const WINTER: i64 = 1_673_784_000;
/// 2023-07-15 12:00 UTC.
const SUMMER: i64 = 1_689_422_400;

#[test]
fn the_offset_is_a_whole_number_of_minutes_within_a_day() {
    for instant in [WINTER, SUMMER, 0, -86_400 * 365] {
        let offset = SystemZone.offset_seconds(instant);
        assert_eq!(offset % 60, 0, "{offset}");
        assert!((-14 * 3600..=14 * 3600).contains(&offset), "{offset}");
    }
}

#[test]
fn the_local_clock_turns_a_local_time_back_into_the_same_instant() {
    let clock = LocalClock::new(SystemZone);
    for instant in [WINTER, SUMMER] {
        let local = instant + i64::from(clock.utc_offset_seconds(instant));
        assert_eq!(clock.local_to_epoch(local), instant);
    }
}

#[test]
fn an_instant_outside_the_calendar_has_no_offset() {
    assert_eq!(SystemZone.offset_seconds(i64::MAX), 0);
}
