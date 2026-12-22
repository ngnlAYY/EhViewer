//! The events the download manager reports, as one typed stream.

use std::sync::{Arc, Mutex};

use ehviewer_spider::Fatal;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::item::Item;
use ehviewer_locks::Locked;

/// One observation of the download list or of the running download. The
/// download is shared by every subscriber.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A failure the user must act on; every download is stopped after it.
    Fatal(Fatal),
    /// A download started.
    Started(Arc<Item>),
    /// The running download made progress.
    Progress(Arc<Item>),
    /// The running download ended, finished or failed.
    Finished(Arc<Item>),
    /// The running download was stopped.
    Cancelled(Arc<Item>),
    /// A download changed: its state, progress, label or artists.
    Changed(Arc<Item>),
    /// A download was removed from the list.
    Removed(Arc<Item>),
}

/// The subscribers of the events.
#[derive(Default)]
pub(crate) struct Events {
    listeners: Mutex<Vec<UnboundedSender<Event>>>,
}

impl Events {
    /// A channel of the events from now on; it ends when the receiver is
    /// dropped.
    pub(crate) fn subscribe(&self) -> UnboundedReceiver<Event> {
        let (sender, receiver) = unbounded_channel();
        self.listeners.locked().push(sender);
        receiver
    }

    /// Sends `event` to every subscriber that is still there.
    pub(crate) fn emit(&self, event: &Event) {
        self.listeners
            .locked()
            .retain(|listener| listener.send(event.clone()).is_ok());
    }
}

#[cfg(test)]
mod tests;
