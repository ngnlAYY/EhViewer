//! Rolling transfer speed over a window of monotonic time.
//!
//! The caller owns a [`SpeedWindow`], reports every received chunk with the
//! current monotonic clock in nanoseconds and samples the speed whenever it
//! needs one. Samples older than the window are dropped on every report, so
//! the memory stays bounded even when nobody samples.

use crate::InvalidInput;
use std::collections::BTreeMap;

const MIN_WINDOW_NANOS: i64 = 10_000_000;
const MAX_SAMPLES: usize = 65_536;

/// One rolling measurement window.
#[derive(Debug)]
pub struct SpeedWindow {
    window_nanos: i64,
    start: Option<i64>,
    received: BTreeMap<i64, u32>,
}

impl SpeedWindow {
    /// Creates a window of `window_nanos`, which is at least ten milliseconds.
    ///
    /// # Errors
    /// Returns [`InvalidInput`] for a shorter window.
    pub fn new(window_nanos: i64) -> Result<Self, InvalidInput> {
        if window_nanos < MIN_WINDOW_NANOS {
            return Err(InvalidInput);
        }
        Ok(Self {
            window_nanos,
            start: None,
            received: BTreeMap::new(),
        })
    }

    /// Clears all measurements.
    pub fn reset(&mut self) {
        self.start = None;
        self.received.clear();
    }

    /// Records a chunk of `bytes` received at `now`, dropping samples that
    /// fell out of the window.
    ///
    /// A second chunk at the same instant replaces the first.
    ///
    /// # Errors
    /// Returns [`InvalidInput`] when the window already holds 65,536 samples
    /// at other instants.
    pub fn track(&mut self, now: i64, bytes: u32) -> Result<(), InvalidInput> {
        self.prune(now.saturating_sub(self.window_nanos));
        if self.received.len() >= MAX_SAMPLES && !self.received.contains_key(&now) {
            return Err(InvalidInput);
        }
        self.start.get_or_insert(now);
        self.received.insert(now, bytes);
        Ok(())
    }

    fn prune(&mut self, cutoff: i64) {
        while self
            .received
            .first_key_value()
            .is_some_and(|(time, _)| *time < cutoff)
        {
            self.received.pop_first();
        }
    }

    /// Samples bytes per second at `now`.
    ///
    /// The result is `None` until the first chunk and zero for a stalled
    /// transfer. The divisor is the time since the first chunk, clamped to
    /// the range from ten milliseconds to the window length; the quotient
    /// truncates toward zero.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "the speed is a floating point quotient truncated to whole bytes per second"
    )]
    pub fn sample(&mut self, now: i64) -> Option<i64> {
        let start = self.start?;
        let window = now
            .saturating_sub(start)
            .clamp(MIN_WINDOW_NANOS, self.window_nanos);
        self.prune(now.saturating_sub(window));
        let total: i64 = self.received.values().map(|bytes| i64::from(*bytes)).sum();
        Some((total as f64 / (window as f64 / 1_000_000_000.0)) as i64)
    }
}

#[cfg(test)]
mod tests;
