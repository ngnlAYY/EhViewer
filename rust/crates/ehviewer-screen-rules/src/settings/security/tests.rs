use super::{Action, Effect, State, View};

use Action::{AuthenticationFinished, Paused, Resumed, WindowFocused};
use Effect::{LaunchAuthentication, ReportError};

const SECOND: i64 = 1_000_000_000;
const T0: i64 = SECOND;
const MINUTE: i64 = 60 * SECOND;

const LOCKED: View = View { locked: true };
const UNLOCKED: View = View { locked: false };

const fn resumed(security: bool, delay_minutes: i32, now: i64) -> Action {
    Resumed {
        security,
        delay_minutes,
        now,
    }
}

fn opened(now: i64) -> State {
    let mut state = State::new(true, now);
    state.update(WindowFocused);
    state.update(AuthenticationFinished { succeeded: true });
    state
}

#[test]
fn a_new_lock_follows_the_preference() {
    assert_eq!(State::new(true, T0).view(), LOCKED);
    assert_eq!(State::new(false, T0).view(), UNLOCKED);
}

#[test]
fn focus_starts_one_authentication_at_a_time_until_one_succeeds() {
    let mut state = State::new(true, T0);
    assert_eq!(state.update(WindowFocused), vec![LaunchAuthentication]);
    assert_eq!(state.update(WindowFocused), [] as [_; 0]);
    assert_eq!(
        state.update(AuthenticationFinished { succeeded: false }),
        vec![ReportError]
    );
    assert_eq!(state.view(), LOCKED);
    assert_eq!(state.update(WindowFocused), vec![LaunchAuthentication]);
    assert_eq!(
        state.update(AuthenticationFinished { succeeded: true }),
        [] as [_; 0]
    );
    assert_eq!(state.view(), UNLOCKED);
    assert_eq!(state.update(WindowFocused), [] as [_; 0]);
    assert_eq!(state.view(), UNLOCKED);
}

#[test]
fn the_lock_closes_on_resume_only_after_longer_than_the_delay() {
    let mut state = opened(T0);
    state.update(Paused {
        now: T0 + 10 * SECOND,
    });
    assert_eq!(state.view(), UNLOCKED);
    assert_eq!(
        state.update(resumed(true, 1, T0 + 10 * SECOND + MINUTE)),
        [] as [_; 0]
    );
    assert_eq!(state.view(), UNLOCKED);
    state.update(Paused {
        now: T0 + 10 * SECOND + MINUTE,
    });
    assert_eq!(
        state.update(resumed(true, 1, T0 + 10 * SECOND + 2 * MINUTE + 1)),
        [] as [_; 0]
    );
    assert_eq!(state.view(), LOCKED);
}

#[test]
fn a_closed_lock_keeps_the_time_it_was_last_left_open() {
    // The lock opened at T0 is left at T0, the leave time a new lock notes.
    let mut state = opened(T0);
    state.update(resumed(true, 0, T0 + 1));
    assert_eq!(state.view(), LOCKED);
    state.update(Paused {
        now: T0 + 5 * MINUTE,
    });
    state.update(WindowFocused);
    state.update(AuthenticationFinished { succeeded: true });
    state.update(resumed(true, 10, T0 + 10 * MINUTE + 1));
    assert_eq!(state.view(), LOCKED);
}

#[test]
fn the_preference_closes_but_never_opens_the_lock() {
    let mut open = State::new(false, T0);
    open.update(resumed(false, 0, T0 + 1_000 * MINUTE));
    assert_eq!(open.view(), UNLOCKED);
    open.update(Paused {
        now: T0 + 1_000 * MINUTE,
    });
    open.update(resumed(true, 0, T0 + 1_000 * MINUTE + 1));
    assert_eq!(open.view(), LOCKED);
    let mut closed = State::new(true, T0);
    closed.update(resumed(false, 0, T0 + 1_000 * MINUTE));
    assert_eq!(closed.view(), LOCKED);
}

#[test]
fn elapsed_time_and_delay_are_compared_without_overflow() {
    let oldest = State::new(false, i64::MIN);
    // About 584 years, which is less than the longest delay of about 4,083
    // years.
    let mut longest = oldest;
    longest.update(resumed(true, i32::MAX, i64::MAX));
    assert_eq!(longest.view(), UNLOCKED);
    let mut negative = oldest;
    negative.update(resumed(true, -1, i64::MIN));
    assert_eq!(negative.view(), LOCKED);
    let mut backwards = State::new(false, i64::MAX);
    backwards.update(resumed(true, 0, i64::MIN));
    assert_eq!(backwards.view(), UNLOCKED);
}

#[test]
fn a_lock_the_device_cannot_authenticate_for_opens() {
    let mut state = State::new(true, T0);
    state.update(WindowFocused);
    assert_eq!(state.update(Action::Unavailable), [] as [_; 0]);
    assert_eq!(state.view(), UNLOCKED);
    state.update(resumed(true, 0, T0 + SECOND));
    assert_eq!(state.view(), LOCKED);
    assert_eq!(state.update(WindowFocused), vec![LaunchAuthentication]);
}
