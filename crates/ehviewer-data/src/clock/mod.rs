//! The time of day the data services read.

use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS_PER_DAY: i64 = 86_400;

/// The wall clock and the time zone of the device.
pub trait Clock: Send + Sync {
    /// Milliseconds since the Unix epoch.
    fn now_millis(&self) -> i64;

    /// The offset of local time from UTC, in seconds, at the instant
    /// `epoch_seconds`.
    fn utc_offset_seconds(&self, epoch_seconds: i64) -> i32;

    /// The instant, in seconds since the Unix epoch, at which the local clock
    /// reads `local_seconds` (seconds since the epoch as the local date and
    /// time would count them in UTC).
    ///
    /// A local time that occurs twice, when the clocks are set back, resolves
    /// to its first occurrence; one that never occurs, when they are set
    /// forward, resolves with the offset in force before the change.
    fn local_to_epoch(&self, local_seconds: i64) -> i64 {
        let before = self.utc_offset_seconds(local_seconds.saturating_sub(SECONDS_PER_DAY));
        let after = self.utc_offset_seconds(local_seconds.saturating_add(SECONDS_PER_DAY));
        [before, after]
            .into_iter()
            .map(|offset| (offset, local_seconds.saturating_sub(i64::from(offset))))
            .filter(|(offset, instant)| self.utc_offset_seconds(*instant) == *offset)
            .map(|(_, instant)| instant)
            .min()
            .unwrap_or_else(|| local_seconds.saturating_sub(i64::from(before)))
    }
}

/// The time zone of the device: the offset of local time from UTC at an
/// instant, daylight saving time included.
pub trait Zone: Send + Sync {
    /// The offset of local time from UTC, in seconds, at the instant
    /// `epoch_seconds`.
    fn offset_seconds(&self, epoch_seconds: i64) -> i32;
}

impl<Z: Zone + ?Sized> Zone for std::sync::Arc<Z> {
    fn offset_seconds(&self, epoch_seconds: i64) -> i32 {
        (**self).offset_seconds(epoch_seconds)
    }
}

/// The system clock with local time in the zone `Z`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalClock<Z> {
    zone: Z,
}

impl<Z: Zone> LocalClock<Z> {
    /// The system clock in `zone`.
    #[must_use]
    pub const fn new(zone: Z) -> Self {
        Self { zone }
    }
}

impl<Z: Zone> Clock for LocalClock<Z> {
    fn now_millis(&self) -> i64 {
        UtcClock.now_millis()
    }

    fn utc_offset_seconds(&self, epoch_seconds: i64) -> i32 {
        self.zone.offset_seconds(epoch_seconds)
    }
}

/// The system clock with local time equal to UTC.
#[derive(Clone, Copy, Debug, Default)]
pub struct UtcClock;

impl Clock for UtcClock {
    fn now_millis(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            })
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

/// Renders an instant as the list's posted time, `yyyy-MM-dd HH:mm` in local
/// time.
pub(crate) fn format_posted(clock: &dyn Clock, epoch_seconds: i64) -> String {
    let local = epoch_seconds.saturating_add(i64::from(clock.utc_offset_seconds(epoch_seconds)));
    let days = local.div_euclid(SECONDS_PER_DAY);
    let seconds = local.rem_euclid(SECONDS_PER_DAY);
    let (year, month, day) = civil_date(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        seconds / 3600,
        seconds % 3600 / 60
    )
}

/// Renders an instant as `yyyy-MM-dd-HH-mm-ss-SSS` in local time, the form a
/// file name carries.
#[must_use]
pub fn format_file_time(clock: &dyn Clock, epoch_millis: i64) -> String {
    let epoch_seconds = epoch_millis.div_euclid(1000);
    let local = epoch_seconds.saturating_add(i64::from(clock.utc_offset_seconds(epoch_seconds)));
    let (year, month, day) = civil_date(local.div_euclid(SECONDS_PER_DAY));
    let seconds = local.rem_euclid(SECONDS_PER_DAY);
    format!(
        "{year:04}-{month:02}-{day:02}-{:02}-{:02}-{:02}-{:03}",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60,
        epoch_millis.rem_euclid(1000)
    )
}

/// The proleptic Gregorian date of a day count since 1970-01-01.
fn civil_date(days: i64) -> (i64, i64, i64) {
    let shifted = days.saturating_add(719_468);
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;
