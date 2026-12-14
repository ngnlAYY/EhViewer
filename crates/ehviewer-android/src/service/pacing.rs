//! At most one post per slot and interval, the latest operation winning.

use std::time::Duration;

use ehviewer_download::notification::{Operation, POST_INTERVAL, Slot};

/// The slot an operation acts on.
#[must_use]
pub const fn slot(operation: &Operation) -> Slot {
    match operation {
        Operation::Notify(notification) | Operation::Foreground(notification) => notification.slot,
        Operation::Cancel(slot) => *slot,
    }
}

#[derive(Debug, Default)]
struct Lane {
    /// When the slot last ran an operation.
    last: Option<Duration>,
    /// The operation that waits for the interval to pass.
    pending: Option<Operation>,
}

impl Lane {
    /// When the slot may run its next operation.
    fn ready_at(&self) -> Duration {
        self.last
            .map_or(Duration::ZERO, |last| last + POST_INTERVAL)
    }
}

/// Holds back the operations of each slot so that one runs per
/// [`POST_INTERVAL`]. Times are measured from any fixed origin.
#[derive(Debug, Default)]
pub struct Pacer {
    lanes: [Lane; 3],
}

impl Pacer {
    /// Queues `operation` in its slot, replacing the one that waits there.
    pub fn submit(&mut self, operation: Operation) {
        let index = slot(&operation) as usize;
        self.lanes[index].pending = Some(operation);
    }

    /// The operations whose slot may run them at `now`, in slot order. Each
    /// starts the interval of its slot.
    pub fn due(&mut self, now: Duration) -> Vec<Operation> {
        let mut due = Vec::new();
        for lane in &mut self.lanes {
            if lane.pending.is_some() && now >= lane.ready_at() {
                due.extend(lane.pending.take());
                lane.last = Some(now);
            }
        }
        due
    }

    /// How long until the next waiting operation may run; `None` when none
    /// waits.
    #[must_use]
    pub fn next_due(&self, now: Duration) -> Option<Duration> {
        self.lanes
            .iter()
            .filter(|lane| lane.pending.is_some())
            .map(|lane| lane.ready_at().saturating_sub(now))
            .min()
    }

    /// Every waiting operation, in slot order, regardless of the interval.
    pub fn drain(&mut self) -> Vec<Operation> {
        self.lanes
            .iter_mut()
            .filter_map(|lane| lane.pending.take())
            .collect()
    }
}
