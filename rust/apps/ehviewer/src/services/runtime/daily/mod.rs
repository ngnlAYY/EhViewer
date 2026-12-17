//! The daily event check as a job the platform scheduler runs.

use ehviewer_data::clock::Clock;
use ehviewer_data::dawn::Schedule;

use crate::services::Error;
use crate::services::startup::REQUEST_NEWS_TIME;

/// The platform's scheduler of the daily check: one unique periodic job.
pub trait DailyScheduler: Send + Sync {
    /// Makes the job match `schedule`: with a schedule, the job replaces any
    /// existing one; without it, the job is cancelled.
    ///
    /// # Errors
    /// [`Error::Platform`] when the scheduler refuses; the existing job stays
    /// then.
    fn schedule(&self, schedule: Option<&Schedule>) -> Result<(), Error>;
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
        .map_err(|_| Error::Setting(REQUEST_NEWS_TIME))
}

#[cfg(test)]
mod tests;
