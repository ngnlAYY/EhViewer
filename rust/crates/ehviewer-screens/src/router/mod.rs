//! The platform's answers, routed to the screen that asked.

use std::collections::HashMap;

use ehviewer_effects::event::{Event, Events, Ticket};

use crate::navigator::{EntryId, Tag};
use crate::scope;

/// An answer and who it is for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Routed {
    /// The screen that made the request.
    pub owner: EntryId,
    /// The tag the screen gave the request.
    pub tag: Tag,
    /// The answer.
    pub event: Event,
}

/// The one owner of the platform's [`Events`]. A screen's request that waits
/// for the user is registered under its ticket; its answer goes to that screen.
/// Answers for a screen that left, and answers nobody asked for, are dropped.
#[derive(Debug)]
pub struct Router {
    events: Events,
    waiting: HashMap<Ticket, (EntryId, Tag)>,
}

impl Router {
    /// A router over `events`, each of which wakes the pump.
    #[must_use]
    pub fn new(events: Events) -> Self {
        events.on_send(scope::wake);
        Self {
            events,
            waiting: HashMap::new(),
        }
    }

    /// Expects the answer of `ticket` for `owner`'s request `tag`.
    pub fn register(&mut self, ticket: Ticket, owner: EntryId, tag: Tag) {
        self.waiting.insert(ticket, (owner, tag));
    }

    /// Forgets every request of `owner`.
    pub fn forget(&mut self, owner: EntryId) {
        self.waiting.retain(|_, (waiting, _)| *waiting != owner);
    }

    /// How many requests wait for an answer.
    #[cfg(test)]
    fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// The answers that arrived, in order, for the screens that still wait.
    pub fn drain(&mut self) -> Vec<Routed> {
        let mut routed = Vec::new();
        while let Some(event) = self.events.try_recv() {
            if let Some((owner, tag)) = self.waiting.remove(&event.ticket()) {
                routed.push(Routed { owner, tag, event });
            }
        }
        routed
    }
}

#[cfg(test)]
mod tests;
