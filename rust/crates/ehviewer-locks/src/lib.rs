//! The one way the workspace takes a mutex.
//!
//! No mutex of the application guards a value a panic can leave half written:
//! holders replace whole values or push whole entries. A lock whose holder
//! panicked therefore still gives its value.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Takes a mutex whether or not an earlier holder panicked.
pub trait Locked<T: ?Sized> {
    /// The guard of the mutex.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T: ?Sized> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
