//! Work that finishes although its caller stops waiting.

use std::future::Future;
use std::panic;

use tokio::task::JoinHandle;

/// Runs `work` on its own task and returns when it is done.
///
/// Dropping the returned future stops the wait, not the work: the task runs to
/// its end on the runtime. A panic of the work propagates to the waiting
/// caller.
///
/// # Panics
/// When `work` panics, and when called outside a Tokio runtime.
pub async fn run_to_completion(work: impl Future<Output = ()> + Send + 'static) {
    finish(tokio::spawn(work)).await;
}

async fn finish(task: JoinHandle<()>) {
    if let Err(error) = task.await
        && error.is_panic()
    {
        panic::resume_unwind(error.into_panic());
    }
}

#[cfg(test)]
mod tests;
