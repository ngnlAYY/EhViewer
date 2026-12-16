//! The application lock over the stack: it covers the application once
//! the content composed, where the device can authenticate, until the user
//! authenticates, and sends the application to the background when an
//! authentication fails.

use super::{Answer, Command, EntryId, Model, Navigator, Tag};
use crate::settings::Lock;

/// The owner of the lock's requests.
pub(super) const LOCK: EntryId = EntryId::new(u64::MAX - 1);

impl Navigator {
    /// Whether the lock covers the application.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.shell.view().lock_overlay && self.lock.as_ref().is_some_and(Lock::locked)
    }

    /// The window gained focus while the lock covers the application: the
    /// lock asks to authenticate with a prompt titled `title`.
    pub fn lock_focused(&mut self, title: String) {
        if self.locked()
            && let Some(lock) = &mut self.lock
        {
            lock.window_focused(title);
        }
    }

    /// The monotonic time since the navigator started, in nanoseconds.
    pub(super) fn monotonic(&self) -> i64 {
        i64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    /// The activity resumed or, when not `resumed`, paused: the lock notes
    /// when the application was left and closes after the delay away.
    pub(super) fn lock_lifecycle(&mut self, resumed: bool) {
        let now = self.monotonic();
        if let Some(lock) = &mut self.lock {
            if resumed {
                lock.resumed(now);
            } else {
                lock.paused(now);
            }
        }
    }

    /// Performs what the lock asks of the platform; `true` when it asked
    /// for something.
    pub(super) fn pump_lock(&mut self) -> bool {
        let Some(lock) = &mut self.lock else {
            return false;
        };
        let commands = lock.pump();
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

    /// Hands the lock the platform's answer to its request `tag`.
    pub(super) fn lock_answered(&mut self, tag: Tag, answer: Answer) {
        if let Some(lock) = &mut self.lock {
            lock.answered(tag, answer);
        }
    }
}
