//! The periodic job of the daily check.

use std::fmt;
use std::time::Duration;

/// The name of the unique periodic job.
pub const WORK_NAME: &str = "DailyCheckWork";

/// The time between runs.
pub const PERIOD: Duration = Duration::from_hours(24);

const MILLIS_PER_DAY: i64 = 86_400_000;
const SECONDS_PER_DAY: i32 = 86_400;

/// A time of day outside one day, in seconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutOfDay(pub i32);

impl fmt::Display for OutOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} seconds is not a time of day", self.0)
    }
}

impl std::error::Error for OutOfDay {}

/// The periodic job that runs the daily check. Enqueuing it replaces the job
/// of the same name; the scheduler runs it only while the network is
/// connected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Schedule {
    /// The time until the first run, in whole seconds.
    pub initial_delay: Duration,
    /// The time between runs.
    pub period: Duration,
}

impl Schedule {
    /// The job for the check at `time_of_day` seconds after local midnight,
    /// planned at `now_millis` since the epoch. `offset_at` is the offset of
    /// the local time zone from UTC, in seconds, at an instant in epoch
    /// milliseconds. The first run is the next occurrence of the time of day,
    /// today when it has not passed.
    ///
    /// # Errors
    /// [`OutOfDay`] for a time outside one day.
    pub fn plan(
        time_of_day: i32,
        now_millis: i64,
        mut offset_at: impl FnMut(i64) -> i32,
    ) -> Result<Self, OutOfDay> {
        if !(0..SECONDS_PER_DAY).contains(&time_of_day) {
            return Err(OutOfDay(time_of_day));
        }
        let now_offset = i64::from(offset_at(now_millis)) * 1000;
        let midnight = now_millis
            .saturating_add(now_offset)
            .div_euclid(MILLIS_PER_DAY)
            * MILLIS_PER_DAY;
        let local = midnight + i64::from(time_of_day) * 1000;
        // The offset in force at the target instant, found from the offset now.
        let target_offset = i64::from(offset_at(local - now_offset)) * 1000;
        let mut delay = local - target_offset - now_millis;
        if delay < 0 {
            delay += MILLIS_PER_DAY;
        }
        Ok(Self {
            initial_delay: Duration::from_secs(delay.unsigned_abs() / 1000),
            period: PERIOD,
        })
    }
}
