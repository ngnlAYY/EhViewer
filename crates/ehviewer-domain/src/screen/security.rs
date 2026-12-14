//! The app lock's state: the lock covers the app until the user
//! authenticates.
//!
//! The lock keeps three values, none of which survives recreation: `locked`,
//! first the lock preference's value; whether an authentication is running;
//! and when the app was last left while unlocked, first the moment the lock
//! was created. When the app resumes with the lock enabled and longer than
//! the delay has passed since it was left, the lock closes. When it pauses
//! unlocked, it notes the time. While it is locked and its window gains
//! focus, it starts an authentication unless one is running. Success opens
//! the lock; any other result reports an error, which sends the app to the
//! background.
//!
//! The module reads no clock: the platform passes its monotonic time, in
//! nanoseconds, with each action that needs it, and the elapsed time is
//! compared with the delay exactly. The window's focus is reported only
//! while the lock covers the app; a report that arrives after the lock
//! opened starts nothing.

const NANOS_PER_MINUTE: i128 = 60_000_000_000;

/// What happened to the lock, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The activity resumed.
    Resumed {
        /// The lock preference is enabled.
        security: bool,
        /// The lock delay preference, in minutes.
        delay_minutes: i32,
        /// The platform's monotonic time, in nanoseconds.
        now: i64,
    },
    /// The activity paused, or the lock left the composition.
    Paused {
        /// The platform's monotonic time, in nanoseconds.
        now: i64,
    },
    /// The locked screen's window gained focus.
    WindowFocused,
    /// The authentication ended.
    AuthenticationFinished {
        /// Whether it succeeded.
        succeeded: bool,
    },
}

/// What the screen renders.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct View {
    /// The lock covers the app.
    pub locked: bool,
}

/// An effect the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Start the system authentication; report `AuthenticationFinished`.
    LaunchAuthentication,
    /// The authentication failed: report the error.
    ReportError,
}

/// The lock's state. An authentication runs only while the lock is closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct State {
    locked: bool,
    authenticating: bool,
    /// When the app was last left unlocked, in the platform's monotonic time.
    left_at: i64,
}

impl State {
    /// A new lock, closed when `security` (the lock preference) is enabled;
    /// `now` is the platform's monotonic time, in nanoseconds.
    #[must_use]
    pub const fn new(security: bool, now: i64) -> Self {
        Self {
            locked: security,
            authenticating: false,
            left_at: now,
        }
    }

    /// Applies one action and returns the effects to run, in order.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = Vec::new();
        match action {
            Action::Resumed {
                security,
                delay_minutes,
                now,
            } => {
                let delay = i128::from(delay_minutes) * NANOS_PER_MINUTE;
                if security && i128::from(now) - i128::from(self.left_at) > delay {
                    self.locked = true;
                }
            }
            Action::Paused { now } => {
                if !self.locked {
                    self.left_at = now;
                }
            }
            Action::WindowFocused => {
                if self.locked && !self.authenticating {
                    self.authenticating = true;
                    effects.push(Effect::LaunchAuthentication);
                }
            }
            Action::AuthenticationFinished { succeeded } => {
                self.authenticating = false;
                if succeeded {
                    self.locked = false;
                } else {
                    effects.push(Effect::ReportError);
                }
            }
        }
        effects
    }

    /// What the screen renders.
    #[must_use]
    pub const fn view(&self) -> View {
        View {
            locked: self.locked,
        }
    }
}

#[cfg(test)]
mod tests;
