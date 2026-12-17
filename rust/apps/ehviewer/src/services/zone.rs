//! The host's time zone.

use ehviewer_data::clock::Zone;

/// The time zone the process runs in, as the system reports it, daylight
/// saving time included.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemZone;

impl Zone for SystemZone {
    fn offset_seconds(&self, epoch_seconds: i64) -> i32 {
        use chrono::{Local, Offset as _, TimeZone as _};
        Local
            .timestamp_opt(epoch_seconds, 0)
            .single()
            .map_or(0, |time| time.offset().fix().local_minus_utc())
    }
}

#[cfg(test)]
mod tests;
