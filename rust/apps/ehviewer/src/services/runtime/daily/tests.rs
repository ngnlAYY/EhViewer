use std::time::Duration;

use ehviewer_data::clock::Clock;

use super::plan;
use crate::services::Error;

struct Noon;

impl Clock for Noon {
    fn now_millis(&self) -> i64 {
        12 * 3_600_000
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

#[test]
fn the_check_is_off_without_the_setting() {
    assert_eq!(plan(false, 3600, &Noon).unwrap(), None);
    assert_eq!(plan(false, -1, &Noon).unwrap(), None);
}

#[test]
fn the_check_is_planned_in_the_time_of_the_clock() {
    let schedule = plan(true, 13 * 3600, &Noon).unwrap().unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_hours(1));
    assert_eq!(schedule.period, Duration::from_hours(24));
}

#[test]
fn a_time_outside_one_day_is_an_unusable_setting() {
    for time in [-1, 86_400] {
        assert!(matches!(
            plan(true, time, &Noon),
            Err(Error::Setting("request_news_time"))
        ));
    }
}
