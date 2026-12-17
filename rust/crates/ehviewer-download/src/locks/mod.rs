//! Mutex access that survives a panic in another thread.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks a mutex whose data stays valid after a panic.
pub(crate) trait Locked<T> {
    /// The guard of the mutex.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
