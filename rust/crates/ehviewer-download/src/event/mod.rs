//! The events the download manager reports, as one typed stream.

use std::sync::Mutex;

use ehviewer_spider::Fatal;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::item::Item;
use crate::locks::Locked;

/// One observation of the download list or of the running download.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A failure the user must act on; every download is stopped after it.
    Fatal(Fatal),
    /// A download started.
    Started(Item),
    /// The running download made progress.
    Progress(Item),
    /// The running download ended, finished or failed.
    Finished(Item),
    /// The running download was stopped.
    Cancelled(Item),
    /// A download changed: its state, progress, label or artists.
    Changed(Item),
    /// A download was removed from the list.
    Removed(Item),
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
