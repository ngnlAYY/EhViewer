//! The check for newer versions a list screen offers over [`Versions`].
//!
//! A screen runs at most one check at a time. The check asks step by step and
//! tells the screen after each step, which then reads its marks again, and once
//! when it is over, with what to say ([`Outcome`]). Cancelling it and leaving
//! the screen stop it for good: the task that asks is aborted and nothing of it
//! arrives afterwards. A screen that stays below another one goes on checking.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use tokio::runtime::Handle;

use crate::env::{CheckFeed, CheckScope, CheckStep, Failure, Versions};
use crate::navigator::Context;
use crate::scope::{Scope, Slot};

/// How far the running check has come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Progress {
    /// The galleries asked about so far.
    pub done: usize,
    /// The galleries of the check.
    pub total: usize,
}

/// What a check that is over says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Every gallery was asked about.
    Found {
        /// How many of the described galleries have a newer version.
        newer: usize,
        /// How many galleries the site described; those it refused are not
        /// among them.
        checked: usize,
    },
    /// A failure ended the check.
    Failed(Failure),
}

/// What the running check just told.
pub(crate) enum Update {
    /// It asked about more galleries.
    Step,
    /// It is over.
    Over(Outcome),
}

struct Message(Box<dyn CheckFeed>, Option<Result<CheckStep, Failure>>);

/// The running check. Its work has a scope of its own, so that dropping it
/// aborts the work and discards what the work has sent.
struct Running {
    scope: Scope<Message>,
    last: Option<CheckStep>,
}

impl Running {
    fn ask(&mut self, mut feed: Box<dyn CheckFeed>) {
        let _ = self.scope.spawn(&Slot::default(), async move {
            let step = feed.next().await;
            Message(feed, step)
        });
    }
}

/// The check of one screen.
pub(crate) struct VersionCheck {
    versions: Arc<dyn Versions>,
    handle: Handle,
    running: Option<Running>,
}

impl VersionCheck {
    pub(crate) fn new(context: &Context) -> Self {
        Self {
            versions: context.env.versions(),
            handle: context.env.handle(),
            running: None,
        }
    }

    /// Starts a check of `scope`, unless one runs.
    pub(crate) fn start(&mut self, scope: CheckScope) {
        if self.running.is_none() {
            let mut running = Running {
                scope: Scope::new(self.handle.clone()),
                last: None,
            };
            running.ask(self.versions.check(scope));
            self.running = Some(running);
        }
    }

    /// Stops the running check; what it learned stays.
    pub(crate) fn cancel(&mut self) {
        self.running = None;
    }

    /// How far the running check has come; `None` when none runs or it has
    /// not read its galleries yet.
    pub(crate) fn progress(&self) -> Option<Progress> {
        let step = self.running.as_ref()?.last?;
        Some(Progress {
            done: step.done,
            total: step.total,
        })
    }

    /// Takes what the check told since the last call. One step is asked at a
    /// time, so there is at most one thing to take.
    pub(crate) fn pump(&mut self) -> Option<Update> {
        let running = self.running.as_mut()?;
        let Message(feed, step) = running.scope.try_next()?;
        Some(match step {
            Some(Ok(step)) => {
                running.last = Some(step);
                running.ask(feed);
                Update::Step
            }
            Some(Err(failure)) => {
                self.running = None;
                Update::Over(Outcome::Failed(failure))
            }
            None => {
                let (newer, checked) = running
                    .last
                    .map_or((0, 0), |step| (step.newer, step.done - step.refused));
                self.running = None;
                Update::Over(Outcome::Found { newer, checked })
            }
        })
    }
}
