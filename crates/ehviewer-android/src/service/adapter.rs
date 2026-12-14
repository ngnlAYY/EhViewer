//! The rules that turn service steps into platform calls.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ehviewer_download::notification::{CHANNEL, Channel, Notification, Operation, Slot};
use ehviewer_download::service::{Keep, Step};
use tokio::sync::Notify;

use super::intent::Request;
use super::pacing::Pacer;

/// What the Android service, its notifications and its wake lock do.
///
/// Every method returns after the platform finished; a failed call is logged
/// by the implementation and not reported, so one failed notification does not
/// stop the downloads.
pub trait Platform: Send + Sync + 'static {
    /// Creates the notification channel; the platform keeps an existing one.
    fn create_channel(&self, channel: &Channel);
    /// Posts `notification` under its slot.
    fn notify(&self, notification: &Notification);
    /// Shows `notification` as the foreground service's.
    fn foreground(&self, notification: &Notification);
    /// Removes the notification of `slot`.
    fn cancel(&self, slot: Slot);
    /// Whether the user allows this application's notifications.
    fn notifications_allowed(&self) -> bool;
    /// The SDK level of the device.
    fn sdk_level(&self) -> u32;
    /// Takes the partial wake lock; holding it again is harmless.
    fn hold_wake_lock(&self);
    /// Releases the wake lock.
    fn release_wake_lock(&self);
    /// Starts the service in the foreground with `request`.
    fn start_service(&self, request: Request);
    /// Stops the service from outside.
    fn stop_service(&self);
    /// Stops the service from inside, after it ran.
    fn stop_self(&self);
}

struct State {
    pacer: Pacer,
    wake_lock: bool,
    closed: bool,
}

/// One run of the service: applies its steps to the platform.
///
/// - Notification operations pass the [`Pacer`]: one per slot and
///   [`POST_INTERVAL`](ehviewer_download::notification::POST_INTERVAL), the
///   latest winning. A post needs the user's permission; the foreground
///   notification and the removal do not.
/// - The wake lock is held exactly while the last [`Keep`] is
///   [`Keep::Hold`]; [`Keep::Release`] also stops the service.
/// - After [`Adapter::close`] no call reaches the platform.
pub struct Adapter<P> {
    platform: Arc<P>,
    state: Mutex<State>,
    changed: Notify,
}

impl<P: Platform> Adapter<P> {
    /// An adapter over `platform` that has posted nothing.
    #[must_use]
    pub fn new(platform: Arc<P>) -> Self {
        Self {
            platform,
            state: Mutex::new(State {
                pacer: Pacer::default(),
                wake_lock: false,
                closed: false,
            }),
            changed: Notify::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Creates the notification channel.
    pub fn create_channel(&self) {
        self.platform.create_channel(&CHANNEL);
    }

    /// Applies `step` at `now`: its operations, then its keep decision.
    pub fn apply(&self, step: &Step, now: Duration) {
        let mut state = self.state();
        if state.closed {
            return;
        }
        for operation in &step.operations {
            state.pacer.submit(operation.clone());
        }
        let due = state.pacer.due(now);
        self.run(&due);
        self.keep(&mut state, step.keep);
        drop(state);
        self.changed.notify_one();
    }

    /// Applies a keep decision alone.
    pub fn apply_keep(&self, keep: Keep) {
        let mut state = self.state();
        if !state.closed {
            self.keep(&mut state, keep);
        }
    }

    /// Runs the operations whose interval has passed at `now`.
    pub fn flush(&self, now: Duration) {
        let mut state = self.state();
        if state.closed {
            return;
        }
        let due = state.pacer.due(now);
        self.run(&due);
    }

    /// How long until a waiting operation may run.
    #[must_use]
    pub fn next_due(&self, now: Duration) -> Option<Duration> {
        self.state().pacer.next_due(now)
    }

    /// Waits until a step may have changed what waits.
    pub async fn changed(&self) {
        self.changed.notified().await;
    }

    /// Whether [`Adapter::close`] ran.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.state().closed
    }

    /// Ends the run: posts the notifications and removals that still wait,
    /// whatever their interval, and releases the wake lock. The foreground
    /// notification that waits is dropped with the service.
    pub fn close(&self) {
        let mut state = self.state();
        if state.closed {
            return;
        }
        let waiting = state.pacer.drain();
        for operation in waiting {
            if !matches!(operation, Operation::Foreground(_)) {
                self.run(&[operation]);
            }
        }
        if state.wake_lock {
            state.wake_lock = false;
            self.platform.release_wake_lock();
        }
        state.closed = true;
        drop(state);
        self.changed.notify_one();
    }

    fn run(&self, operations: &[Operation]) {
        for operation in operations {
            match operation {
                Operation::Notify(notification) => {
                    if self.platform.notifications_allowed() {
                        self.platform.notify(notification);
                    }
                }
                Operation::Foreground(notification) => self.platform.foreground(notification),
                Operation::Cancel(slot) => self.platform.cancel(*slot),
            }
        }
    }

    fn keep(&self, state: &mut State, keep: Keep) {
        match keep {
            Keep::Hold if !state.wake_lock => {
                state.wake_lock = true;
                self.platform.hold_wake_lock();
            }
            Keep::Release => {
                if state.wake_lock {
                    state.wake_lock = false;
                    self.platform.release_wake_lock();
                }
                self.platform.stop_self();
            }
            Keep::Hold => {}
        }
    }
}
