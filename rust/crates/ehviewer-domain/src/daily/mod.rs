//! Daily-check eligibility.
//!
//! The caller owns scheduling, sign-in state, persistence, HTTP, notifications
//! and the clock. This module receives sanitized facts and returns the UTC day
//! plus whether the network check should run.

const SECONDS_PER_DAY: i64 = 86_400;

/// The decision applied before any network effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decision {
    /// Current UTC epoch day, by truncating division.
    pub today: i32,
    /// Whether to request the event pane now.
    pub should_check: bool,
}

/// Decides one daily check without reading state or causing effects.
///
/// `signed_in` is whether the application currently has an authenticated
/// session. `last_dawn_days` is the UTC day persisted after the most recent
/// successful event response. `now_epoch_seconds` is whole Unix seconds captured
/// once from the clock.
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
mod tests {
    use super::decide;

    #[test]
    fn checks_only_signed_in_users_on_a_new_utc_day() {
        let now = 11 * 86_400;
        assert!(!decide(false, 10, now).should_check);
        assert!(decide(true, 10, now).should_check);
        assert!(!decide(true, 11, now).should_check);
    }

    #[test]
    fn epoch_day_truncates_toward_zero() {
        assert_eq!(decide(true, -1, -1).today, 0);
    }
}
