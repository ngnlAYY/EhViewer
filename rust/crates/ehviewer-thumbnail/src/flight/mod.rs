//! One load per key at a time.
//!
//! A load enters its key and waits for the loads of the same key that entered
//! before it. Dropping the future of a load, waiting or running, releases its
//! place for the next.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::OwnedMutexGuard;

use ehviewer_locks::Locked;

struct Line {
    turn: Arc<tokio::sync::Mutex<()>>,
    loads: usize,
}

/// The loads in progress by key.
#[derive(Default)]
pub(crate) struct Flights {
    lines: Mutex<HashMap<String, Line>>,
}

/// A load's registration at its key; the key's line is forgotten when the
/// last registration of it ends.
struct Registration {
    flights: Arc<Flights>,
    key: String,
}

impl Drop for Registration {
    fn drop(&mut self) {
        let mut lines = self.flights.lines.locked();
        if let Some(line) = lines.get_mut(&self.key) {
            line.loads -= 1;
            if line.loads == 0 {
                lines.remove(&self.key);
            }
        }
    }
}

/// The turn of one load at its key.
pub(crate) struct Place {
    _turn: OwnedMutexGuard<()>,
    _registration: Registration,
    waited: bool,
}

impl Place {
    /// Whether another load of the key had the turn when this one entered.
    pub(crate) fn waited(&self) -> bool {
        self.waited
    }
}

impl Flights {
    /// Waits for the turn of `key`.
    pub(crate) async fn enter(self: &Arc<Self>, key: &str) -> Place {
        let turn = {
            let mut lines = self.lines.locked();
            let line = lines.entry(key.to_owned()).or_insert_with(|| Line {
                turn: Arc::default(),
                loads: 0,
            });
            line.loads += 1;
            Arc::clone(&line.turn)
        };
        let registration = Registration {
            flights: Arc::clone(self),
            key: key.to_owned(),
        };
        let (turn, waited) = match Arc::clone(&turn).try_lock_owned() {
            Ok(turn) => (turn, false),
            Err(_) => (turn.lock_owned().await, true),
        };
        Place {
            _turn: turn,
            _registration: registration,
            waited,
        }
    }

    /// The keys with a load in progress.
    #[cfg(test)]
    fn keys(&self) -> usize {
        self.lines.locked().len()
    }
}

#[cfg(test)]
mod tests;
