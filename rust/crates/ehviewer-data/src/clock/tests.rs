use super::*;

struct Fixed(i32);

impl Clock for Fixed {
    fn now_millis(&self) -> i64 {
        0
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        self.0
    }
}

#[test]
fn the_posted_time_is_year_month_day_hour_minute() {
    assert_eq!(format_posted(&Fixed(0), 0), "1970-01-01 00:00");
    assert_eq!(format_posted(&Fixed(0), 1_700_000_000), "2023-11-14 22:13");
    assert_eq!(format_posted(&Fixed(0), 951_782_400), "2000-02-29 00:00");
    assert_eq!(
        format_posted(&Fixed(0), 951_868_800 + 86_399),
        "2000-03-01 23:59"
    );
}

#[test]
fn the_posted_time_uses_the_offset_at_that_instant() {
    assert_eq!(
        format_posted(&Fixed(8 * 3600), 1_700_000_000),
        "2023-11-15 06:13"
    );
    assert_eq!(format_posted(&Fixed(-5 * 3600), 3600), "1969-12-31 20:00");
}

#[test]
fn instants_before_the_epoch_render_in_the_previous_day() {
    assert_eq!(format_posted(&Fixed(0), -1), "1969-12-31 23:59");
}

#[test]
fn the_utc_clock_reads_the_system_time_at_offset_zero() {
    assert!(UtcClock.now_millis() > 1_700_000_000_000);
    assert_eq!(UtcClock.utc_offset_seconds(0), 0);
}

/// A zone that sets the clocks forward one hour at `forward` and back at
/// `back`, like a zone with daylight saving time.
struct Saving {
    standard: i32,
    forward: i64,
    back: i64,
}

impl Zone for Saving {
    fn offset_seconds(&self, epoch_seconds: i64) -> i32 {
        if (self.forward..self.back).contains(&epoch_seconds) {
            self.standard + 3600
        } else {
            self.standard
        }
    }
}

/// New York in 2024: UTC-5, UTC-4 from 2024-03-10 07:00 to 2024-11-03 06:00 UTC.
const NEW_YORK: Saving = Saving {
    standard: -5 * 3600,
    forward: 1_710_054_000,
    back: 1_730_613_600,
};

const NEW_YORK_LOCAL: LocalClock<Saving> = LocalClock::new(NEW_YORK);

#[test]
fn the_local_clock_reads_the_system_time_and_the_offset_of_its_zone() {
    assert!(NEW_YORK_LOCAL.now_millis() > 1_700_000_000_000);
    assert_eq!(NEW_YORK_LOCAL.utc_offset_seconds(1_704_067_200), -5 * 3600);
    assert_eq!(NEW_YORK_LOCAL.utc_offset_seconds(1_720_000_000), -4 * 3600);
}

#[test]
fn the_posted_time_follows_daylight_saving_time() {
    // 2024-01-01 12:00 UTC and 2024-07-01 12:00 UTC.
    assert_eq!(
        format_posted(&NEW_YORK_LOCAL, 1_704_110_400),
        "2024-01-01 07:00"
    );
    assert_eq!(
        format_posted(&NEW_YORK_LOCAL, 1_719_835_200),
        "2024-07-01 08:00"
    );
}

#[test]
fn a_local_time_in_an_ordinary_day_resolves_with_its_offset() {
    // 2024-06-01 09:00 local is 13:00 UTC.
    let local = 1_717_232_400;
    assert_eq!(NEW_YORK_LOCAL.local_to_epoch(local), local + 4 * 3600);
    assert_eq!(Fixed(3600).local_to_epoch(local), local - 3600);
}

#[test]
fn a_local_time_that_never_occurs_resolves_with_the_offset_before_the_change() {
    // 2024-03-10 02:30 local does not exist; the clocks go from 02:00 to 03:00.
    let local = 1_710_037_800;
    assert_eq!(NEW_YORK_LOCAL.local_to_epoch(local), local + 5 * 3600);
}

#[test]
fn a_local_time_that_occurs_twice_resolves_to_its_first_occurrence() {
    // 2024-11-03 01:30 local occurs at 05:30 UTC (UTC-4) and at 06:30 UTC.
    let local = 1_730_597_400;
    assert_eq!(NEW_YORK_LOCAL.local_to_epoch(local), local + 4 * 3600);
}

#[test]
fn a_local_time_a_day_after_a_change_uses_the_new_offset() {
    // 2024-03-11 09:00 local, the day after the clocks went forward.
    let local = 1_710_147_600;
    assert_eq!(NEW_YORK_LOCAL.local_to_epoch(local), local + 4 * 3600);
}

#[test]
fn a_file_time_has_milliseconds_and_the_local_offset() {
    assert_eq!(format_file_time(&Fixed(0), 0), "1970-01-01-00-00-00-000");
    assert_eq!(
        format_file_time(&Fixed(8 * 3600), 1_700_000_000_123),
        "2023-11-15-06-13-20-123"
    );
    assert_eq!(
        format_file_time(&NEW_YORK_LOCAL, 1_719_835_200_005),
        "2024-07-01-08-00-00-005"
    );
}

#[test]
fn a_file_time_before_the_epoch_counts_back_from_the_previous_day() {
    assert_eq!(format_file_time(&Fixed(0), -1), "1969-12-31-23-59-59-999");
}

#[test]
fn a_shared_zone_is_a_zone() {
    let shared: std::sync::Arc<dyn Zone> = std::sync::Arc::new(NEW_YORK);
    assert_eq!(
        LocalClock::new(shared).utc_offset_seconds(1_704_067_200),
        -5 * 3600
    );
}
