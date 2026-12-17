//! The snackbar host: one snackbar shows at a time, the rest wait in order.

use std::collections::VecDeque;

/// How long a snackbar stays.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Duration {
    /// A few seconds.
    Short,
    /// Until it is dismissed or acted on.
    Indefinite,
}

/// What a snackbar says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Message {
    /// The device has no network.
    NoNetwork,
    /// The update check failed with the given text.
    UpdateFailed(String),
    /// A tip from a screen.
    Tip(String),
    /// The active network is metered.
    MeteredNetwork,
    /// The clipboard holds a gallery URL.
    ClipboardGalleryUrl,
}

/// A snackbar to show.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snackbar {
    /// What it says.
    pub message: Message,
    /// It offers an action button.
    pub action: bool,
    /// It offers a dismiss button.
    pub dismiss_action: bool,
    /// How long it stays: indefinite when it offers an action.
    pub duration: Duration,
}

impl Snackbar {
    /// A snackbar without a button.
    #[must_use]
    pub const fn plain(message: Message) -> Self {
        Self {
            message,
            action: false,
            dismiss_action: false,
            duration: Duration::Short,
        }
    }

    /// A snackbar with an action button and a dismiss button.
    #[must_use]
    pub const fn with_action(message: Message) -> Self {
        Self {
            message,
            action: true,
            dismiss_action: true,
            duration: Duration::Indefinite,
        }
    }
}

/// How a snackbar ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnackbarResult {
    /// It timed out or was dismissed.
    Dismissed,
    /// Its action button was pressed.
    ActionPerformed,
}

/// Who asked for a snackbar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Owner {
    /// The startup checks.
    Startup,
    /// A tip.
    Tip,
    /// The metered-network warning.
    Metered,
    /// The clipboard check.
    Clipboard,
}

/// The queue of snackbars; the first entry shows.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Queue {
    entries: VecDeque<(Owner, Snackbar)>,
}

impl Queue {
    /// The snackbar showing.
    #[must_use]
    pub fn showing(&self) -> Option<&Snackbar> {
        self.entries.front().map(|(_, snackbar)| snackbar)
    }

    /// Queues a snackbar; it is returned when it shows at once.
    pub fn push(&mut self, owner: Owner, snackbar: Snackbar) -> Option<Snackbar> {
        self.entries.push_back((owner, snackbar));
        if self.entries.len() == 1 {
            self.showing().cloned()
        } else {
            None
        }
    }

    /// The showing snackbar ended: its owner and the snackbar that shows next.
    pub fn finish(&mut self) -> Option<(Owner, Option<Snackbar>)> {
        let (owner, _) = self.entries.pop_front()?;
        Some((owner, self.showing().cloned()))
    }

    /// Removes every snackbar of `owner`. Returns whether the showing one went
    /// and the snackbar that shows next in that case.
    pub fn remove(&mut self, owner: Owner) -> Removal {
        let showing_removed = self
            .entries
            .front()
            .is_some_and(|(front, _)| *front == owner);
        self.entries.retain(|(entry, _)| *entry != owner);
        Removal {
            showing_removed,
            next: if showing_removed {
                self.showing().cloned()
            } else {
                None
            },
        }
    }
}

/// The outcome of removing an owner's snackbars.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Removal {
    /// The snackbar on screen was removed and must be dismissed.
    pub showing_removed: bool,
    /// The snackbar that shows in its place.
    pub next: Option<Snackbar>,
}

#[cfg(test)]
mod tests;
