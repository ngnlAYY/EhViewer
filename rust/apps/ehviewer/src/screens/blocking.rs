//! Helpers for running blocking storage, database and filesystem calls off
//! Tokio worker threads.

use ehviewer_screens::env::{Failure, Work};

use super::failure::failure;

/// Runs a blocking call off Tokio worker threads; panics resume on the caller.
pub(super) fn blocking<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> Work<T> {
    Box::pin(async move {
        match tokio::task::spawn_blocking(call).await {
            Ok(value) => value,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    })
}

/// Runs a fallible blocking call off Tokio worker threads, mapping join errors
/// into [`Failure`].
pub(super) async fn offload<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(call)
        .await
        .unwrap_or_else(|error| Err(failure(error)))
}

/// Returns a [`Work`] running a fallible blocking call off Tokio worker threads.
pub(super) fn try_blocking<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Work<Result<T, Failure>> {
    Box::pin(offload(call))
}
