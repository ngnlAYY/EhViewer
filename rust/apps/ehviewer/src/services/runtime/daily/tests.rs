use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_data::clock::Clock;
use ehviewer_data::dawn::Schedule;
use ehviewer_preferences::preferences::Value;

use super::{DailyScheduler, plan};
use crate::services::testing::{closed_origin, desktop, start, store};
use crate::services::{Desktop, Error, Host, Services};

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

/// A scheduler that records the jobs it is given.
#[derive(Default)]
struct Recorder(Mutex<Vec<Option<Schedule>>>);

impl DailyScheduler for Recorder {
    fn schedule(&self, schedule: Option<&Schedule>) -> Result<(), Error> {
        self.0.lock().unwrap().push(schedule.copied());
        Ok(())
    }
}

/// A scheduler the platform refuses to use.
struct Refusing;

impl DailyScheduler for Refusing {
    fn schedule(&self, _schedule: Option<&Schedule>) -> Result<(), Error> {
        Err(Error::Platform(std::io::ErrorKind::PermissionDenied))
    }
}

/// A desktop platform with a scheduler.
struct Scheduling {
    desktop: Desktop,
    scheduler: Arc<dyn DailyScheduler>,
}

impl Host for Scheduling {
    fn environment(&self) -> &crate::services::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn crate::services::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &crate::services::Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn daily_scheduler(&self) -> Option<Arc<dyn DailyScheduler>> {
        Some(Arc::clone(&self.scheduler))
    }
}

fn scheduling(root: &Path, scheduler: Arc<dyn DailyScheduler>) -> Scheduling {
    Scheduling {
        desktop: desktop(root, &closed_origin()),
        scheduler,
    }
}

#[test]
fn the_daily_check_is_scheduled_in_local_time_when_the_services_start() {
    let root = tempfile::tempdir().unwrap();
    store(
        root.path(),
        &[
            ("request_news", Value::Boolean(true)),
            ("request_news_time", Value::Integer(3600)),
        ],
    );
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    let jobs = recorder.0.lock().unwrap();
    let [Some(job)] = jobs.as_slice() else {
        panic!("one job expected: {jobs:?}");
    };
    assert!(job.initial_delay <= std::time::Duration::from_hours(24));
    assert_eq!(job.period, std::time::Duration::from_hours(24));
}

#[test]
fn a_switched_off_daily_check_cancels_the_job_at_start() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert_eq!(*recorder.0.lock().unwrap(), [None]);
}

#[test]
fn a_process_started_for_a_job_does_not_schedule_it_again() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start_for_job(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert!(recorder.0.lock().unwrap().is_empty());
    services.changes().request_news(true, 7200).unwrap();
    assert_eq!(recorder.0.lock().unwrap().len(), 1);
}

#[test]
fn a_process_started_for_the_download_service_does_not_schedule_the_job() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start_for_service(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert!(services.initialized());
    assert!(recorder.0.lock().unwrap().is_empty());
}

#[test]
fn a_refused_job_does_not_stop_the_services() {
    let root = tempfile::tempdir().unwrap();
    let services = Services::start(&scheduling(root.path(), Arc::new(Refusing))).unwrap();
    services.wait_for_background();
    assert!(matches!(
        services.changes().request_news(true, 60),
        Err(Error::Platform(std::io::ErrorKind::PermissionDenied))
    ));
}

#[test]
fn changing_the_daily_check_stores_the_settings_and_reschedules_or_cancels_the_job() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    services.changes().request_news(true, 3600).unwrap();
    services.changes().request_news(false, 3600).unwrap();
    let jobs = recorder.0.lock().unwrap();
    assert_eq!(jobs.len(), 3);
    assert!(jobs[1].is_some());
    assert_eq!(jobs[2], None);
    let stored = services.settings.with(Clone::clone).unwrap();
    assert_eq!(stored.get("request_news"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("request_news_time"), Some(&Value::Integer(3600)));
}

#[test]
fn a_time_outside_one_day_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert!(matches!(
        services.changes().request_news(true, 86_400),
        Err(Error::Setting("request_news_time"))
    ));
    assert_eq!(recorder.0.lock().unwrap().len(), 1);
    assert_eq!(
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("request_news"),
        None
    );
}

#[test]
fn without_a_scheduler_the_settings_are_stored_alone() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    services.changes().request_news(true, 60).unwrap();
    let stored = services.settings.with(Clone::clone).unwrap();
    assert_eq!(stored.get("request_news"), Some(&Value::Boolean(true)));
}
