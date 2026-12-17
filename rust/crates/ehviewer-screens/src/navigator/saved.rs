//! The back stack as a value that survives a restart.

use super::entry::Target;
use super::model::Saved;

/// One saved entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedEntry {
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
