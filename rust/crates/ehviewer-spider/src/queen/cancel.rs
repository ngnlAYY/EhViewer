//! Cooperative cancellation of one job.

use std::future::Future;
use std::sync::Arc;

use tokio::sync::watch;

/// Why a job was cancelled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Reason {
    /// Another job takes this one's place, so it records nothing.
    ForceRetry,
    /// The job left the pages the reader keeps alive, or the queen stopped.
    Dropped,
}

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

    /// Whether both are handles of one job's cancellation.
    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.signal, &other.signal)
    }

    pub(crate) fn reason(&self) -> Option<Reason> {
        *self.signal.borrow()
    }

    pub(crate) async fn cancelled(&self) -> Reason {
        let mut signal = self.signal.subscribe();
        match signal.wait_for(Option::is_some).await {
            Ok(reason) => (*reason).unwrap_or(Reason::Dropped),
            Err(_) => Reason::Dropped,
        }
    }

    pub(crate) async fn run<T>(&self, future: impl Future<Output = T>) -> Result<T, Reason> {
        tokio::select! {
            biased;
            reason = self.cancelled() => Err(reason),
            value = future => Ok(value),
        }
    }
}
