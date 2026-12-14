use super::*;

struct Zone(i32);

impl Clock for Zone {
    fn now_millis(&self) -> i64 {
        0
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        self.0
    }
}

#[test]
fn the_posted_time_is_year_month_day_hour_minute() {
    assert_eq!(format_posted(&Zone(0), 0), "1970-01-01 00:00");
    assert_eq!(format_posted(&Zone(0), 1_700_000_000), "2023-11-14 22:13");
    assert_eq!(format_posted(&Zone(0), 951_782_400), "2000-02-29 00:00");
    assert_eq!(
        format_posted(&Zone(0), 951_868_800 + 86_399),
        "2000-03-01 23:59"
    );
}

#[test]
fn the_posted_time_uses_the_offset_at_that_instant() {
    assert_eq!(
        format_posted(&Zone(8 * 3600), 1_700_000_000),
        "2023-11-15 06:13"
    );
    assert_eq!(format_posted(&Zone(-5 * 3600), 3600), "1969-12-31 20:00");
}

#[test]
fn instants_before_the_epoch_render_in_the_previous_day() {
    assert_eq!(format_posted(&Zone(0), -1), "1969-12-31 23:59");
}

#[test]
fn the_utc_clock_reads_the_system_time_at_offset_zero() {
    assert!(UtcClock.now_millis() > 1_700_000_000_000);
    assert_eq!(UtcClock.utc_offset_seconds(0), 0);
}
