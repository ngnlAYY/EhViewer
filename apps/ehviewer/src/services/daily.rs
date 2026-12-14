//! The schedule of the daily event check, as data.

use std::time::Duration;

use ehviewer_data::clock::Clock;

use super::Error;
use super::startup::Startup;

/// The name of the unique periodic job.
pub const WORK_NAME: &str = "DailyCheckWork";

const SECONDS_PER_DAY: i64 = 86_400;
const MILLIS_PER_DAY: i64 = SECONDS_PER_DAY * 1000;

/// A periodic job that runs the daily check. Enqueuing it replaces a job of
/// the same name; the scheduler runs it only while the network is connected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DailyCheck {
    /// The time until the first run: the next occurrence of the configured
    /// local time of day, today when it has not passed.
    pub initial_delay: Duration,
    /// The time between runs.
    pub period: Duration,
}

impl DailyCheck {
    /// The job `startup` asks for at the time of `clock`, whose local time
    /// of day is the one the setting names; `None` while the check is off.
    ///
    /// The configured time is resolved on the local date of today, so a
    /// change of the clocks between now and then moves the delay with it.
    ///
    /// # Errors
    /// [`Error::Setting`] for a time of day outside one day.
    pub fn plan(startup: &Startup, clock: &dyn Clock) -> Result<Option<Self>, Error> {
        if !startup.request_news {
            return Ok(None);
        }
        let time = i64::from(startup.request_news_time);
        if !(0..SECONDS_PER_DAY).contains(&time) {
            return Err(Error::Setting("request_news_time"));
        }
        let now = clock.now_millis();
        let seconds = now.div_euclid(1000);
        let local = seconds.saturating_add(i64::from(clock.utc_offset_seconds(seconds)));
        let midnight = local.div_euclid(SECONDS_PER_DAY) * SECONDS_PER_DAY;
        let mut delay = clock
            .local_to_epoch(midnight + time)
            .saturating_mul(1000)
            .saturating_sub(now);
        if delay < 0 {
            delay += MILLIS_PER_DAY;
        }
        Ok(Some(Self {
            initial_delay: Duration::from_secs((delay / 1000).unsigned_abs()),
            period: Duration::from_secs(SECONDS_PER_DAY.unsigned_abs()),
        }))
    }
}

#[cfg(test)]
mod tests;
