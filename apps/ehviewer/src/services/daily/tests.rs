use std::time::Duration;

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
    }
}

const DAY: u64 = 86_400;

#[test]
fn the_check_is_off_without_the_setting() {
    assert_eq!(DailyCheck::plan(&startup(false, 3600), 0, 0).unwrap(), None);
}

#[test]
fn a_time_later_today_runs_today() {
    let plan = DailyCheck::plan(&startup(true, 3600), 10 * DAY.cast_signed() + 600, 0)
        .unwrap()
        .unwrap();
    assert_eq!(plan.initial_delay, Duration::from_mins(50));
    assert_eq!(plan.period, Duration::from_secs(DAY));
}

#[test]
fn a_time_that_has_passed_runs_tomorrow() {
    let plan = DailyCheck::plan(&startup(true, 3600), 10 * DAY.cast_signed() + 7200, 0)
        .unwrap()
        .unwrap();
    assert_eq!(plan.initial_delay, Duration::from_secs(DAY - 3600));
}

#[test]
fn the_exact_time_runs_now() {
    let plan = DailyCheck::plan(&startup(true, 3600), 3600, 0)
        .unwrap()
        .unwrap();
    assert_eq!(plan.initial_delay, Duration::ZERO);
}

#[test]
fn local_time_follows_the_utc_offset() {
    let plan = DailyCheck::plan(&startup(true, 0), 0, -3600)
        .unwrap()
        .unwrap();
    assert_eq!(plan.initial_delay, Duration::from_hours(1));
}

#[test]
fn a_time_outside_one_day_is_refused() {
    for time in [-1, 86_400] {
        assert!(matches!(
            DailyCheck::plan(&startup(true, time), 0, 0),
            Err(Error::Setting("request_news_time"))
        ));
    }
}
