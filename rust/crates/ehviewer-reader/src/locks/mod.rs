//! Mutex access that survives a panicked holder.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locking that keeps going after another thread panicked while holding the
/// lock; every guarded value is left consistent between its statements.
pub(crate) trait Locked<T> {
    /// The guard of the lock.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
