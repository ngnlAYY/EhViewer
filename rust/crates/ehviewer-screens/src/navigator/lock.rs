//! The application lock over the stack: with the lock setting on, it covers
//! the application once the content composed, except where the device cannot
//! authenticate at the last resume, until the user authenticates, and sends
//! the application to the background when an authentication fails.

use super::{Answer, Command, EntryId, Model, Navigator, Tag};

/// The owner of the lock's requests.
pub(super) const LOCK: EntryId = EntryId::new(u64::MAX - 1);

impl Navigator {
    /// Whether the lock covers the application.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.shell.view().lock_overlay && self.lock.locked()
    }

    /// The window gained focus while the lock covers the application: the
    /// lock asks to authenticate with a prompt titled `title`.
    pub fn lock_focused(&mut self, title: String) {
        if self.locked() {
            self.lock.window_focused(title);
        }
    }

    /// The monotonic time since the navigator started, in nanoseconds.
    pub(super) fn monotonic(&self) -> i64 {
        i64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    pub(super) fn lock_lifecycle(&mut self, resumed: bool) {
        let now = self.monotonic();
        if resumed {
            self.lock.resumed(now);
        } else {
            self.lock.paused(now);
        }
    }

    /// Performs what the lock asks of the platform; `true` when it asked
    /// for something.
    pub(super) fn pump_lock(&mut self) -> bool {
        let commands = self.lock.pump();
        let moved = !commands.is_empty();
        for command in commands {
            if let Command::Platform { request, tag } = command
                && let Some(answer) = self.platform(LOCK, request, tag)
            {
                self.lock_answered(tag, answer);
            }
        }
        moved
    }

    pub(super) fn lock_answered(&mut self, tag: Tag, answer: Answer) {
        self.lock.answered(tag, answer);
    }
}
