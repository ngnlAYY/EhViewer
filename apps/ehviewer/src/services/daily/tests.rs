use std::time::Duration;

use ehviewer_data::clock::{Clock, LocalClock, Zone};

use super::DailyCheck;
use crate::services::Error;
use crate::services::startup::Startup;

fn startup(request_news: bool, time: i32) -> Startup {
    Startup {
        read_cache_mib: 640,
        desktop_site: true,
        preload_pages: 5,
        hardware_threshold: 16384,
        crop_borders: false,
        japanese_title: false,
        request_news,
        request_news_time: time,
        save_crash_log: true,
        media_scan: false,
    }
}

const DAY: u64 = 86_400;

/// A clock that stands still at `now_millis`, in a zone of fixed offset.
struct Fixed {
    now_millis: i64,
    offset: i32,
}

impl Clock for Fixed {
    fn now_millis(&self) -> i64 {
        self.now_millis
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        self.offset
    }
}

fn at(seconds: i64, offset: i32) -> Fixed {
    Fixed {
        now_millis: seconds * 1000,
        offset,
    }
}

fn plan(time: i32, clock: &dyn Clock) -> DailyCheck {
    DailyCheck::plan(&startup(true, time), clock)
        .unwrap()
        .unwrap()
}

#[test]
fn the_check_is_off_without_the_setting() {
    assert_eq!(
        DailyCheck::plan(&startup(false, 3600), &at(0, 0)).unwrap(),
        None
    );
}

#[test]
fn a_time_later_today_runs_today() {
    let plan = plan(3600, &at(10 * DAY.cast_signed() + 600, 0));
    assert_eq!(plan.initial_delay, Duration::from_mins(50));
    assert_eq!(plan.period, Duration::from_secs(DAY));
}

#[test]
fn a_time_that_has_passed_runs_tomorrow() {
    let plan = plan(3600, &at(10 * DAY.cast_signed() + 7200, 0));
    assert_eq!(plan.initial_delay, Duration::from_secs(DAY - 3600));
}

#[test]
fn the_exact_time_runs_now() {
    assert_eq!(plan(3600, &at(3600, 0)).initial_delay, Duration::ZERO);
}

#[test]
fn a_part_of_a_second_does_not_add_a_second() {
    let clock = Fixed {
        now_millis: 3_599_500,
        offset: 0,
    };
    assert_eq!(plan(3600, &clock).initial_delay, Duration::ZERO);
}

#[test]
fn local_time_follows_the_utc_offset() {
    assert_eq!(
        plan(0, &at(0, -3600)).initial_delay,
        Duration::from_hours(1)
    );
    assert_eq!(
        plan(0, &at(0, 3600)).initial_delay,
        Duration::from_hours(23)
    );
}

#[test]
fn a_time_outside_one_day_is_refused() {
    for time in [-1, 86_400] {
        assert!(matches!(
            DailyCheck::plan(&startup(true, time), &at(0, 0)),
            Err(Error::Setting("request_news_time"))
        ));
    }
}

/// UTC-5, UTC-4 from 2024-03-10 07:00 to 2024-11-03 06:00 UTC.
struct NewYork;

impl Zone for NewYork {
    fn offset_seconds(&self, epoch_seconds: i64) -> i32 {
        if (1_710_054_000..1_730_613_600).contains(&epoch_seconds) {
            -4 * 3600
        } else {
            -5 * 3600
        }
    }
}

/// The local clock of `NewYork` standing still at `seconds`.
struct Still(i64);

impl Clock for Still {
    fn now_millis(&self) -> i64 {
        self.0 * 1000
    }

    fn utc_offset_seconds(&self, epoch_seconds: i64) -> i32 {
        LocalClock::new(NewYork).utc_offset_seconds(epoch_seconds)
    }
}

#[test]
fn a_run_before_the_clocks_go_forward_comes_an_hour_earlier_by_the_clock() {
    // 2024-03-09 12:00 UTC is 07:00 local; 09:00 local on that day is 14:00 UTC.
    assert_eq!(
        plan(9 * 3600, &Still(1_709_985_600)).initial_delay,
        Duration::from_hours(2)
    );
    // 2024-03-10 06:00 UTC is 01:00 local, an hour before the change; the
    // next 09:00 is at 13:00 UTC, seven hours away rather than eight.
    assert_eq!(
        plan(9 * 3600, &Still(1_710_050_400)).initial_delay,
        Duration::from_hours(7)
    );
}

#[test]
fn a_run_after_the_clocks_go_back_is_planned_with_the_new_offset() {
    // 2024-11-03 05:00 UTC is 01:00 local (UTC-4), before the change at 06:00
    // UTC; 09:00 local is 14:00 UTC.
    assert_eq!(
        plan(9 * 3600, &Still(1_730_610_000)).initial_delay,
        Duration::from_hours(9)
    );
}

#[test]
fn a_time_that_does_not_exist_runs_an_hour_later() {
    // 2024-03-10 02:30 local never occurs; the day starts at 05:00 UTC.
    // From 2024-03-10 05:00 UTC (00:00 local) the job runs at 07:30 UTC.
    assert_eq!(
        plan(2 * 3600 + 1800, &Still(1_710_046_800)).initial_delay,
        Duration::from_mins(150)
    );
}
