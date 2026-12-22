//! The back stack as a value that survives a restart.

use super::Navigator;
use super::entry::{EntryId, Target};
use super::model::Saved;

/// One saved entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedEntry {
    /// The identity the entry had, which it keeps when it is restored; `None`
    /// gives it a new one.
    pub id: Option<EntryId>,
    /// The destination with its arguments.
    pub destination: Target,
    /// What the model kept.
    pub saved: Option<Saved>,
}

/// The saved back stack, bottom entry first. The host persists it; the crate
/// performs no IO.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedStack {
    /// The layout of the value; a stack of another version is not restored.
    pub version: u32,
    /// The entries.
    pub entries: Vec<SavedEntry>,
}

impl Saved {
    /// The text the platform keeps for this state.
    #[must_use]
    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The state `text` holds; `None` for a text [`encode`](Self::encode)
    /// did not write.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

impl SavedStack {
    /// The current layout.
    pub const VERSION: u32 = 1;

    /// A stack of the current version.
    #[must_use]
    pub const fn new(entries: Vec<SavedEntry>) -> Self {
        Self {
            version: Self::VERSION,
            entries,
        }
    }

    /// Whether the stack can be restored: the current version with an entry.
    #[must_use]
    pub fn usable(&self) -> bool {
        self.version == Self::VERSION && !self.entries.is_empty()
    }
}

impl Navigator {
    /// Builds the entries of a start: each keeps the identity it was saved
    /// with, and one without its own gets one that comes after every kept one.
    pub(super) fn restore(&mut self, entries: Vec<SavedEntry>) {
        self.next_id = entries
            .iter()
            .filter_map(|entry| entry.id)
            .map(|id| id.number().saturating_add(1))
            .max()
            .unwrap_or(0);
        for SavedEntry {
            id,
            destination,
            saved,
        } in entries
        {
            let id = id.filter(|id| self.stack.iter().all(|entry| entry.id != *id));
            let id = id.unwrap_or_else(|| self.new_id());
            self.insert(id, destination, saved.as_ref());
        }
    }
}
