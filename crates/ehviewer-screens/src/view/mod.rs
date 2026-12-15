//! The revision a renderer follows.

use std::sync::Arc;

use tokio::sync::watch;

/// A counter that increases whenever view data changes. Clones share it.
///
/// A renderer reads [`revision`](Self::revision) each frame, or waits on a
/// [`subscribe`](Self::subscribe)d receiver, and rebuilds when it moved.
///
/// A [`child`](Self::child) counts the changes of one screen: its bumps move
/// the parent too, so the parent's revision follows every screen while each
/// screen's own revision tells which one changed.
#[derive(Clone, Debug)]
pub struct Changes {
    sender: Arc<watch::Sender<u64>>,
    parent: Option<Box<Changes>>,
}

impl Changes {
    /// A counter at revision 0.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sender: Arc::new(watch::Sender::new(0)),
            parent: None,
        }
    }

    /// A counter at revision 0 whose bumps also bump this one.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            sender: Arc::new(watch::Sender::new(0)),
            parent: Some(Box::new(self.clone())),
        }
    }

    /// Records a change.
    pub fn bump(&self) {
        self.sender.send_modify(|revision| *revision += 1);
        if let Some(parent) = &self.parent {
            parent.bump();
        }
    }

    /// The current revision.
    #[must_use]
    pub fn revision(&self) -> u64 {
        *self.sender.borrow()
    }

    /// A receiver that wakes when the revision moves.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.sender.subscribe()
    }
}

impl Default for Changes {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
