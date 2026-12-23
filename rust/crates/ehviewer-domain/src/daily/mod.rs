//! Daily-check eligibility.

const SECONDS_PER_DAY: i64 = 86_400;

/// The outcome of [`decide`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decision {
    /// Current UTC epoch day, by truncating division.
    pub today: i32,
    /// Whether to request the event pane now.
    pub should_check: bool,
}

/// Decides whether to check today.
///
/// `last_dawn_days` is the UTC epoch day stored after the last successful event response;
/// `now_epoch_seconds` is the current Unix time.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "epoch days outside the i32 range wrap"
)]
pub fn decide(signed_in: bool, last_dawn_days: i32, now_epoch_seconds: i64) -> Decision {
    let today = (now_epoch_seconds / SECONDS_PER_DAY) as i32;
    Decision {
        today,
        should_check: signed_in && last_dawn_days != today,
    }
}

#[cfg(test)]
mod tests;
