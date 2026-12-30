//! One preferences file shared by every part of the application.
//!
//! The services that read and write settings hold clones of one
//! [`SharedPreferences`], so a value one of them writes is read by the others
//! at once and they never race over the scratch file.
//!
//! A [deferred](SharedPreferences::deferred) handle is the only writer of its
//! file: it reads the file once, answers every later read from memory, and
//! persists changes in their order on a writer thread of its own, one write
//! for the changes made while the previous write ran. [`SharedPreferences::flush`]
//! and [`SharedPreferences::commit`] wait for the disk, and so does dropping
//! the last clone.

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::preferences::Preferences;
use crate::store::{Error, PreferencesFile};
use ehviewer_locks::Locked;

/// One preferences file; clones share it and its content.
#[derive(Clone)]
pub struct SharedPreferences {
    deferred: Arc<Deferred>,
    writes: Arc<Writes>,
}

#[derive(Default)]
struct Writes {
    count: AtomicU64,
    notify: OnceLock<fn()>,
}

impl Writes {
    fn tell(&self, changed: bool) {
        if !changed {
            return;
        }
        self.count.fetch_add(1, Ordering::Release);
        if let Some(notify) = self.notify.get() {
            notify();
        }
    }
}

/// The clones' side of a deferred file: dropping the last of them writes what
/// is still in memory only.
struct Deferred(Arc<Queue>);

impl Drop for Deferred {
    fn drop(&mut self) {
        if let Err(error) = self.0.persist() {
            log::error!("preferences write: {error}");
        }
    }
}

struct Queue {
    path: PathBuf,
    memory: Mutex<Memory>,
    /// Held for a whole write, so writes follow each other in the order of
    /// their content.
    file: Mutex<PreferencesFile>,
}

#[derive(Default)]
struct Memory {
    /// The content, once it has been read.
    current: Option<Arc<Preferences>>,
    changes: u64,
    /// The count of changes the file holds.
    stored: u64,
    writing: bool,
}

impl Memory {
    /// Whether the writer ends after a write that started at `attempted`
    /// changes: the file holds the content, or the write failed and no change
    /// arrived since.
    fn writer_done(&self, attempted: u64, failed: bool) -> bool {
        if failed {
            self.changes == attempted
        } else {
            self.stored == self.changes
        }
    }
}

impl Queue {
    fn load<'a>(&self, memory: &'a mut Memory) -> Result<&'a Arc<Preferences>, Error> {
        let current = match memory.current.take() {
            Some(current) => current,
            None => Arc::new(PreferencesFile::new(&self.path).read()?),
        };
        Ok(memory.current.insert(current))
    }

    /// Applies `edit` to the content in memory; whether it changed.
    fn apply(&self, edit: impl FnOnce(&mut Preferences)) -> Result<bool, Error> {
        let mut memory = self.memory.locked();
        let current = self.load(&mut memory)?;
        let mut next = Preferences::clone(current);
        edit(&mut next);
        if next == **current {
            return Ok(false);
        }
        memory.current = Some(Arc::new(next));
        memory.changes += 1;
        Ok(true)
    }

    fn persist(&self) -> Result<(), Error> {
        {
            let memory = self.memory.locked();
            if memory.stored == memory.changes {
                return Ok(());
            }
        }
        let file = self.file.locked();
        let (next, changes) = {
            let memory = self.memory.locked();
            if memory.stored == memory.changes {
                return Ok(());
            }
            (memory.current.clone(), memory.changes)
        };
        if let Some(next) = next {
            file.store(&next)?;
        }
        self.memory.locked().stored = changes;
        Ok(())
    }

    fn schedule(self: &Arc<Self>) {
        if std::mem::replace(&mut self.memory.locked().writing, true) {
            return;
        }
        let queue = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("preferences-writer".to_owned())
            .spawn(move || queue.drain());
        if let Err(error) = spawned {
            log::error!("preferences writer: {error}");
            self.drain();
        }
    }

    /// Writes until the file holds the content, or a write fails with no
    /// change made since it started; the next change or flush tries a failed
    /// write again.
    fn drain(&self) {
        loop {
            let attempted = self.memory.locked().changes;
            let written = self.persist();
            if let Err(error) = &written {
                log::error!("preferences write: {error}");
            }
            let mut memory = self.memory.locked();
            if memory.writer_done(attempted, written.is_err()) {
                memory.writing = false;
                return;
            }
        }
    }
}

impl fmt::Debug for SharedPreferences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedPreferences([redacted])")
    }
}

impl SharedPreferences {
    /// The file at `path`, written behind the changes; nothing is read until
    /// first use. No one else may write the file while a clone lives.
    #[must_use]
    pub fn deferred(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        Self {
            deferred: Arc::new(Deferred(Arc::new(Queue {
                file: Mutex::new(PreferencesFile::new(&path)),
                path,
                memory: Mutex::default(),
            }))),
            writes: Arc::default(),
        }
    }

    /// Runs `read` on the preferences now, without cloning them.
    ///
    /// # Errors
    /// [`Error`] when the content is not in memory and the file cannot be
    /// read.
    pub fn with<R>(&self, read: impl FnOnce(&Preferences) -> R) -> Result<R, Error> {
        let queue = &self.deferred.0;
        let current = Arc::clone(queue.load(&mut queue.memory.locked())?);
        Ok(read(&current))
    }

    /// Applies `edit` to the content in memory and keeps the result when it
    /// differs. Returns whether it did.
    ///
    /// Every reader sees the result on return, and the file is written later;
    /// a failed write is logged.
    ///
    /// # Errors
    /// [`Error`] when the file cannot be read.
    pub fn change(&self, edit: impl FnOnce(&mut Preferences)) -> Result<bool, Error> {
        let changed = self.deferred.0.apply(edit)?;
        if changed {
            self.deferred.0.schedule();
        }
        self.writes.tell(changed);
        Ok(changed)
    }

    /// [`Self::change`], with the file written on return.
    ///
    /// # Errors
    /// [`Error`] when the file cannot be read or written.
    pub fn commit(&self, edit: impl FnOnce(&mut Preferences)) -> Result<bool, Error> {
        let changed = self.deferred.0.apply(edit)?;
        self.writes.tell(changed);
        self.deferred.0.persist()?;
        Ok(changed)
    }

    /// How many changes were made through any clone: a reader that follows
    /// settings reads them again when it moved.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.writes.count.load(Ordering::Acquire)
    }

    /// Has every later change call `notify` on the thread that made it, after
    /// the locks were released. The first call decides.
    pub fn on_change(&self, notify: fn()) {
        let _ = self.writes.notify.set(notify);
    }

    /// Returns once the file holds every change made before the call.
    ///
    /// # Errors
    /// [`Error`] when writing fails; the content stays in memory.
    pub fn flush(&self) -> Result<(), Error> {
        self.deferred.0.persist()
    }
}

#[cfg(test)]
mod tests {
    use super::Memory;

    #[test]
    fn the_writer_goes_on_after_a_failure_only_for_a_later_change() {
        let mut memory = Memory {
            changes: 1,
            ..Memory::default()
        };
        assert!(memory.writer_done(1, true));
        assert!(!memory.writer_done(1, false));
        memory.changes = 2;
        assert!(!memory.writer_done(1, true));
        memory.stored = 2;
        assert!(memory.writer_done(2, false));
    }
}
