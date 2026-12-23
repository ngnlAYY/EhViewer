//! The daily event check as a job the platform scheduler runs, and the
//! notification of an event pane.

use ehviewer_data::clock::Clock;
use ehviewer_data::dawn::Schedule;
use ehviewer_domain::settings::catalog;

use crate::services::Error;

/// The platform's scheduler of the daily check: one unique periodic job.
pub trait DailyScheduler: Send + Sync {
    /// Makes the job match `schedule`: with a schedule, the job replaces any
    /// existing one; without it, the job is cancelled.
    ///
    /// # Errors
    /// [`Error::PlatformCall`] when the scheduler refuses; the existing job stays
    /// then.
    fn schedule(&self, schedule: Option<&Schedule>) -> Result<(), Error>;
}

/// The platform's notification of an event pane.
pub trait EventNotices: Send + Sync {
    /// Posts the notification of the pane `html`; a platform call that fails
    /// is logged.
    fn post(&self, html: &str);
}

/// The job the settings ask for at the time of `clock`: `None` while the
/// check is off, else the schedule of `time_of_day` in local time.
///
/// # Errors
/// [`Error::Setting`] for a time of day outside one day.
pub(in crate::services) fn plan(
    enabled: bool,
    time_of_day: i32,
    clock: &dyn Clock,
) -> Result<Option<Schedule>, Error> {
    if !enabled {
        return Ok(None);
    }
    Schedule::plan(time_of_day, clock)
        .map(Some)
        .map_err(|_| Error::Setting(catalog::REQUEST_NEWS_TIME.key))
}

#[cfg(test)]
mod tests;
