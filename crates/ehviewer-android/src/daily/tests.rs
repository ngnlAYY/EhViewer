use std::cell::RefCell;
use std::time::Duration;

use super::{Notice, Notifier, OutOfDay, Outcome, PERIOD, Schedule, run};

const DAY: i64 = 86_400_000;

fn utc(_: i64) -> i32 {
    0
}

#[test]
fn a_time_later_today_runs_today() {
    let schedule = Schedule::plan(3600, 10 * DAY + 600_000, utc).unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_mins(50));
    assert_eq!(schedule.period, PERIOD);
    assert_eq!(PERIOD, Duration::from_hours(24));
}

#[test]
fn a_time_that_has_passed_runs_tomorrow() {
    let schedule = Schedule::plan(3600, 10 * DAY + 7_200_000, utc).unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_hours(23));
}

#[test]
fn the_exact_time_runs_now() {
    let schedule = Schedule::plan(3600, 10 * DAY + 3_600_000, utc).unwrap();
    assert_eq!(schedule.initial_delay, Duration::ZERO);
}

#[test]
fn the_delay_drops_the_fraction_of_a_second() {
    let schedule = Schedule::plan(3600, 10 * DAY + 3_599_001, utc).unwrap();
    assert_eq!(schedule.initial_delay, Duration::ZERO);
    let schedule = Schedule::plan(3600, 10 * DAY + 3_000_500, utc).unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_secs(599));
}

#[test]
fn local_time_follows_the_zone_offset() {
    // 23:00 UTC is midnight at +01:00, so 01:00 is an hour away.
    let schedule = Schedule::plan(3600, 10 * DAY - 3_600_000, |_| 3600).unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_hours(1));
    // 01:00 UTC is 22:00 the day before at -03:00; midnight is two hours away.
    let schedule = Schedule::plan(0, 10 * DAY + 3_600_000, |_| -10_800).unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_hours(2));
}

#[test]
fn the_offset_at_the_run_decides_across_a_change() {
    // The zone moves from +00:00 to +01:00 at the epoch day 10 02:00 UTC; the
    // 03:00 local run of that day is 02:00 UTC.
    let change = 10 * DAY + 7_200_000;
    let offset = |instant: i64| if instant >= change { 3600 } else { 0 };
    let schedule = Schedule::plan(10_800, 10 * DAY, offset).unwrap();
    assert_eq!(schedule.initial_delay, Duration::from_hours(2));
}

#[test]
fn a_time_outside_one_day_is_refused() {
    for time in [-1, 86_400] {
        assert_eq!(Schedule::plan(time, 0, utc), Err(OutOfDay(time)));
    }
    assert_eq!(OutOfDay(-1).to_string(), "-1 seconds is not a time of day");
}

#[test]
fn only_success_is_recorded_as_success() {
    assert!(Outcome::Success.is_success());
    assert!(!Outcome::Retry.is_success());
}

#[derive(Default)]
struct Recorder {
    posted: RefCell<Vec<Notice<String>>>,
    unreadable: bool,
    unpostable: bool,
}

impl Notifier for Recorder {
    type Text = String;
    type Error = String;

    fn parse(&self, html: &str) -> Result<Notice<String>, String> {
        if self.unreadable {
            return Err("unreadable".to_owned());
        }
        let link = html
            .split_once("href=\"")
            .and_then(|(_, rest)| rest.split_once('"').map(|(url, _)| url.to_owned()));
        Ok(Notice {
            text: html.to_owned(),
            link,
        })
    }

    fn post(&self, notice: Notice<String>) -> Result<(), String> {
        if self.unpostable {
            return Err("denied".to_owned());
        }
        self.posted.borrow_mut().push(notice);
        Ok(())
    }
}

async fn outcome(result: Result<Option<String>, String>, notifier: &Recorder) -> Outcome {
    run(async || result, notifier).await
}

#[tokio::test]
async fn no_event_pane_posts_nothing() {
    let notifier = Recorder::default();
    assert_eq!(outcome(Ok(None), &notifier).await, Outcome::Success);
    assert!(notifier.posted.borrow().is_empty());
}

#[tokio::test]
async fn an_event_pane_is_posted_with_its_first_link() {
    let notifier = Recorder::default();
    let html = "<a href=\"https://e-hentai.org/news\">News</a>".to_owned();
    assert_eq!(
        outcome(Ok(Some(html.clone())), &notifier).await,
        Outcome::Success
    );
    assert_eq!(
        *notifier.posted.borrow(),
        [Notice {
            text: html,
            link: Some("https://e-hentai.org/news".to_owned()),
        }]
    );
}

#[tokio::test]
async fn a_failed_check_is_retried() {
    let notifier = Recorder::default();
    let result = outcome(Err("offline".to_owned()), &notifier).await;
    assert_eq!(result, Outcome::Retry);
    assert!(notifier.posted.borrow().is_empty());
}

#[tokio::test]
async fn an_unreadable_pane_is_retried() {
    let notifier = Recorder {
        unreadable: true,
        ..Recorder::default()
    };
    let result = outcome(Ok(Some("pane".to_owned())), &notifier).await;
    assert_eq!(result, Outcome::Retry);
}

#[tokio::test]
async fn a_notice_that_cannot_be_posted_still_succeeds() {
    let notifier = Recorder {
        unpostable: true,
        ..Recorder::default()
    };
    let result = outcome(Ok(Some("pane".to_owned())), &notifier).await;
    assert_eq!(result, Outcome::Success);
}
