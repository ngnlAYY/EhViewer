//! What comes back from the platform after a request.

use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::request::Uri;

/// The number a request that answers later returns, and its answer carries.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Ticket(u64);

impl Ticket {
    /// The ticket numbered `number`.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The ticket's number.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// A source of tickets; every ticket it hands out is new.
#[derive(Debug, Default)]
pub struct Tickets(AtomicU64);

impl Tickets {
    /// The next ticket.
    pub fn next(&self) -> Ticket {
        Ticket(self.0.fetch_add(1, Ordering::Relaxed))
    }
}

/// An answer the user or the platform gave later.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    /// A picker closed: the chosen address, or `None` when it was dismissed.
    Picked {
        /// The request's ticket.
        ticket: Ticket,
        /// The chosen address.
        uri: Option<Uri>,
    },
    /// A permission request was answered.
    PermissionAnswered {
        /// The request's ticket.
        ticket: Ticket,
        /// Whether the permission is granted.
        granted: bool,
    },
    /// An authentication ended.
    Authenticated {
        /// The request's ticket.
        ticket: Ticket,
        /// Whether the user authenticated; a cancel or an error is not a
        /// success.
        succeeded: bool,
    },
    /// The request could not start: no screen or app can take it.
    Unavailable {
        /// The request's ticket.
        ticket: Ticket,
    },
}

impl Event {
    /// The ticket of the request this answers.
    #[must_use]
    pub const fn ticket(&self) -> Ticket {
        match self {
            Self::Picked { ticket, .. }
            | Self::PermissionAnswered { ticket, .. }
            | Self::Authenticated { ticket, .. }
            | Self::Unavailable { ticket } => *ticket,
        }
    }
}

/// The sending side of the events; a platform implementation holds it.
#[derive(Clone, Debug)]
pub struct Sink(UnboundedSender<Event>);

impl Sink {
    /// Sends `event`; an event nobody receives any more is dropped.
    pub fn send(&self, event: Event) {
        let _ = self.0.send(event);
    }

    /// Whether nobody receives events any more.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.0.is_closed()
    }
}

/// The receiving side of the events, in the order they were sent.
#[derive(Debug)]
pub struct Events(UnboundedReceiver<Event>);

impl Events {
    /// Waits for the next event; `None` once every sink is gone and the
    /// events are read.
    pub async fn recv(&mut self) -> Option<Event> {
        self.0.recv().await
    }

    /// The next event that is already there.
    pub fn try_recv(&mut self) -> Option<Event> {
        self.0.try_recv().ok()
    }
}

/// A new sink and the events it feeds.
#[must_use]
pub fn channel() -> (Sink, Events) {
    let (sender, receiver) = mpsc::unbounded_channel();
    (Sink(sender), Events(receiver))
}

#[cfg(test)]
mod tests;
