//! The schedule of the daily event check, as data.

use std::time::Duration;

use super::Error;
use super::startup::Startup;

/// The name of the unique periodic job.
pub const WORK_NAME: &str = "DailyCheckWork";

const SECONDS_PER_DAY: i64 = 86_400;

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
    /// The job `startup` asks for at `now_epoch_seconds`, with local time
    /// `utc_offset_seconds` from UTC; `None` while the check is off.
    ///
    /// # Errors
    /// [`Error::Setting`] for a time of day outside one day.
    pub fn plan(
        startup: &Startup,
        now_epoch_seconds: i64,
        utc_offset_seconds: i32,
    ) -> Result<Option<Self>, Error> {
        if !startup.request_news {
            return Ok(None);
        }
        let time = i64::from(startup.request_news_time);
        if !(0..SECONDS_PER_DAY).contains(&time) {
            return Err(Error::Setting("request_news_time"));
        }
        let local = now_epoch_seconds.saturating_add(i64::from(utc_offset_seconds));
        let mut delay = time - local.rem_euclid(SECONDS_PER_DAY);
        if delay < 0 {
            delay += SECONDS_PER_DAY;
        }
        Ok(Some(Self {
            initial_delay: Duration::from_secs(delay.unsigned_abs()),
            period: Duration::from_secs(SECONDS_PER_DAY.unsigned_abs()),
        }))
    }
}

#[cfg(test)]
mod tests;
