//! The revision a renderer follows.

use std::sync::Arc;

use tokio::sync::watch;

/// A counter that increases whenever view data changes. Clones share it.
///
/// A renderer reads [`revision`](Self::revision) each frame, or waits on a
/// [`subscribe`](Self::subscribe)d receiver, and rebuilds when it moved.
#[derive(Clone, Debug)]
pub struct Changes(Arc<watch::Sender<u64>>);

impl Changes {
    /// A counter at revision 0.
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(watch::Sender::new(0)))
    }

    /// Records a change.
    pub fn bump(&self) {
        self.0.send_modify(|revision| *revision += 1);
    }

    /// The current revision.
    #[must_use]
    pub fn revision(&self) -> u64 {
        *self.0.borrow()
    }

    /// A receiver that wakes when the revision moves.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.0.subscribe()
    }
}

impl Default for Changes {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
