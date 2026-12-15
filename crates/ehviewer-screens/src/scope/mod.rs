//! The work of one screen.
//!
//! A [`Scope`] runs futures on the host's runtime and returns their results
//! to the screen that spawned them. Dropping or [`cancel`](Scope::cancel)ing
//! the scope aborts the work in flight, so a screen that left the back stack
//! never receives a late answer. A [`Slot`] names one logical request: the
//! result of a request that a newer one superseded is dropped.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::task::JoinSet;

static WAKE: Notify = Notify::const_new();

/// Waits until the work of any scope delivered a result since the last wake.
/// A host that pumps the screens when work finished waits here; a wake that
/// came while nobody waited is kept, so it may be spurious.
pub async fn delivered() {
    WAKE.notified().await;
}

/// The number of one request of a [`Slot`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Token(u64);

/// One logical request of a screen, such as "the list". Clones share it.
#[derive(Clone, Debug, Default)]
pub struct Slot(Arc<AtomicU64>);

impl Slot {
    /// Starts a request and supersedes every earlier one.
    #[must_use]
    pub fn begin(&self) -> Token {
        Token(self.0.fetch_add(1, Ordering::AcqRel) + 1)
    }

    /// Supersedes every request without starting one.
    pub fn invalidate(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }

    /// Whether `token` is the latest request.
    #[must_use]
    pub fn accepts(&self, token: Token) -> bool {
        self.0.load(Ordering::Acquire) == token.0
    }
}

/// A result on its way to the screen.
struct Delivery<M> {
    slot: Slot,
    token: Token,
    message: M,
}

/// The tasks of one screen and the results they return as messages `M`.
pub struct Scope<M> {
    handle: Handle,
    tasks: JoinSet<()>,
    sender: UnboundedSender<Delivery<M>>,
    receiver: UnboundedReceiver<Delivery<M>>,
}

impl<M: Send + 'static> Scope<M> {
    /// A scope whose tasks run on `handle`.
    #[must_use]
    pub fn new(handle: Handle) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        Self {
            handle,
            tasks: JoinSet::new(),
            sender,
            receiver,
        }
    }

    /// Starts `work` as the latest request of `slot`. Its result arrives as
    /// a message unless a newer request of the slot or a cancel came first.
    pub fn spawn<F>(&mut self, slot: &Slot, work: F) -> Token
    where
        F: Future<Output = M> + Send + 'static,
    {
        let token = slot.begin();
        let slot = slot.clone();
        let sender = self.sender.clone();
        self.tasks.spawn_on(
            async move {
                let message = work.await;
                let _ = sender.send(Delivery {
                    slot,
                    token,
                    message,
                });
                WAKE.notify_one();
            },
            &self.handle,
        );
        token
    }

    /// The next message that is already there, skipping superseded ones.
    pub fn try_next(&mut self) -> Option<M> {
        while self.tasks.try_join_next().is_some() {}
        while let Ok(delivery) = self.receiver.try_recv() {
            if delivery.slot.accepts(delivery.token) {
                return Some(delivery.message);
            }
        }
        None
    }

    /// Waits for the next message that is not superseded; pending forever
    /// while no task runs.
    pub async fn next(&mut self) -> M {
        loop {
            if let Some(delivery) = self.receiver.recv().await
                && delivery.slot.accepts(delivery.token)
            {
                return delivery.message;
            }
        }
    }

    /// How many tasks have not ended.
    #[must_use]
    pub fn running(&self) -> usize {
        self.tasks.len()
    }

    /// Aborts every task and takes the messages not yet read, superseded ones
    /// too, so that what they own can be released.
    pub fn finish(&mut self) -> Vec<M> {
        self.tasks.abort_all();
        let mut messages = Vec::new();
        while let Ok(delivery) = self.receiver.try_recv() {
            messages.push(delivery.message);
        }
        messages
    }

    /// Aborts every task and drops the messages not yet read.
    pub fn cancel(&mut self) {
        self.tasks.abort_all();
        while self.receiver.try_recv().is_ok() {}
    }
}

#[cfg(test)]
mod tests;
