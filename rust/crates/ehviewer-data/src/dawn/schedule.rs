use std::fmt;
use std::time::Duration;

use crate::clock::Clock;

/// The time between runs.
pub const PERIOD: Duration = Duration::from_hours(24);

const SECONDS_PER_DAY: i64 = 86_400;
const MILLIS_PER_DAY: i64 = SECONDS_PER_DAY * 1000;

/// A time of day outside one day, in seconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutOfDay(pub i32);

impl fmt::Display for OutOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} seconds is not a time of day", self.0)
    }
}

impl std::error::Error for OutOfDay {}

/// The periodic job that runs the daily check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Schedule {
    /// The time until the first run, in whole seconds.
    pub initial_delay: Duration,
    /// The time between runs.
    pub period: Duration,
}

impl Schedule {
    /// The job for the check at `time_of_day` seconds after local midnight,
    /// planned at the time of `clock`. The first run is the next occurrence of
    /// the time of day, today when it has not passed.
    ///
    /// The time is resolved on the local date of today: a run tomorrow comes 24
    /// hours after today's instant, whatever the clocks do in between.
    ///
    /// # Errors
    /// [`OutOfDay`] for a time outside one day.
    pub fn plan(time_of_day: i32, clock: &dyn Clock) -> Result<Self, OutOfDay> {
        let time = i64::from(time_of_day);
        if !(0..SECONDS_PER_DAY).contains(&time) {
            return Err(OutOfDay(time_of_day));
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
            // A day longer than 24 hours can leave that run in the past too;
            // it is then due at once.
            delay = delay.saturating_add(MILLIS_PER_DAY).max(0);
        }
        Ok(Self {
            initial_delay: Duration::from_secs((delay / 1000).unsigned_abs()),
            period: PERIOD,
        })
    }
}

#[cfg(test)]
mod tests;
