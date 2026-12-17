//! The sinks that receive the page events, by the token the Java side holds.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ehviewer_signin::web_page::Event;

/// Receives the events of one `WebView`, on the thread that reports them.
pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Default)]
struct Table {
    next: i64,
    sinks: BTreeMap<i64, Sink>,
}

/// The sinks of the live `WebView`s.
///
/// A token names one sink: the Java callbacks carry it and a report for a
/// token that was removed is dropped.
pub struct Listeners {
    table: Mutex<Table>,
}

impl Default for Listeners {
    fn default() -> Self {
        Self::new()
    }
}

impl Listeners {
    /// No sinks.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            table: Mutex::new(Table {
                next: 1,
                sinks: BTreeMap::new(),
            }),
        }
    }

    /// Adds `sink` and returns its token.
    pub fn add(&self, sink: Sink) -> i64 {
        let mut table = self.lock();
        let token = table.next;
        table.next += 1;
        table.sinks.insert(token, sink);
        token
    }

    /// Removes the sink of `token`; later reports for it are dropped.
    pub fn remove(&self, token: i64) {
        self.lock().sinks.remove(&token);
    }

    /// Hands `event` to the sink of `token`, outside the lock. Returns
    /// whether a sink took it.
    pub fn report(&self, token: i64, event: Event) -> bool {
        let sink = self.lock().sinks.get(&token).cloned();
        sink.is_some_and(|sink| {
            sink(event);
            true
        })
    }

    fn lock(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests;
