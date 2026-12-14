//! Cooperative cancellation of one job.

use std::future::Future;
use std::sync::Arc;

use tokio::sync::watch;

/// Why a job was cancelled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Reason {
    /// A forced request replaces the job.
    ForceRetry,
    /// The job left the pages the reader keeps alive, or the queen stopped.
    Dropped,
}

/// A cancellation signal shared by a job and the queen that owns it.
#[derive(Clone, Debug)]
pub(crate) struct Cancel {
    signal: Arc<watch::Sender<Option<Reason>>>,
}

impl Cancel {
    pub(crate) fn new() -> Self {
        Self {
            signal: Arc::new(watch::channel(None).0),
        }
    }

    /// Cancels the job; only the first reason counts.
    pub(crate) fn cancel(&self, reason: Reason) {
        self.signal.send_if_modified(|current| {
            let fresh = current.is_none();
            if fresh {
                *current = Some(reason);
            }
            fresh
        });
    }

    /// The reason the job was cancelled, if it was.
    pub(crate) fn reason(&self) -> Option<Reason> {
        *self.signal.borrow()
    }

    /// Waits until the job is cancelled.
    pub(crate) async fn cancelled(&self) -> Reason {
        let mut signal = self.signal.subscribe();
        match signal.wait_for(Option::is_some).await {
            Ok(reason) => (*reason).unwrap_or(Reason::Dropped),
            Err(_) => Reason::Dropped,
        }
    }

    /// Runs `future` unless the job is cancelled first.
    pub(crate) async fn run<T>(&self, future: impl Future<Output = T>) -> Result<T, Reason> {
        tokio::select! {
            biased;
            reason = self.cancelled() => Err(reason),
            value = future => Ok(value),
        }
    }
}
