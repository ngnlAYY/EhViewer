use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use ehviewer_locks::Locked;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use crate::env::{Borrowed, CheckFeed, CheckScope, CheckStep, Failure, Inherited, Versions, Work};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    Check(CheckScope),
    Follow(i64, i64),
    Adopt(i64),
    Answer(i64, i64, bool),
}

type Step = Result<CheckStep, Failure>;

/// A check whose steps the test sends; it ends when the sender is dropped.
struct Feed(UnboundedReceiver<Step>);

impl CheckFeed for Feed {
    fn next(&mut self) -> Borrowed<'_, Option<Step>> {
        Box::pin(self.0.recv())
    }
}

/// Versions a test describes.
#[derive(Default)]
pub(crate) struct ScriptedVersions {
    /// The galleries that have a newer version.
    pub newer: Mutex<HashSet<i64>>,
    /// What each newer gallery takes over.
    pub inherited: Mutex<HashMap<i64, Inherited>>,
    /// The failure the next answer about a replacement gives.
    pub failure: Mutex<Option<Failure>>,
    /// What the next adoption waits for before it completes.
    pub held: Mutex<Option<oneshot::Receiver<()>>>,
    /// The galleries whose adoption ran to its end.
    pub adopted: Arc<Mutex<Vec<i64>>>,
    checks: Mutex<VecDeque<UnboundedReceiver<Step>>>,
    calls: Mutex<Vec<Call>>,
}

impl ScriptedVersions {
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.locked().clone()
    }

    /// Expects one check. It gives the steps sent through the sender, whose
    /// `is_closed` tells that the check was dropped.
    pub(crate) fn expect_check(&self) -> UnboundedSender<Step> {
        let (sender, receiver) = unbounded_channel();
        self.checks.locked().push_back(receiver);
        sender
    }
}

impl Versions for ScriptedVersions {
    fn newer(&self, galleries: &[i64]) -> HashSet<i64> {
        let newer = self.newer.locked();
        galleries
            .iter()
            .copied()
            .filter(|gallery| newer.contains(gallery))
            .collect()
    }

    fn check(&self, scope: CheckScope) -> Box<dyn CheckFeed> {
        self.calls.locked().push(Call::Check(scope));
        Box::new(Feed(
            self.checks.locked().pop_front().expect("an expected check"),
        ))
    }

    fn follow(&self, earlier: i64, newer: i64) {
        self.calls.locked().push(Call::Follow(earlier, newer));
    }

    fn adopt(&self, newer: i64) -> Work<()> {
        self.calls.locked().push(Call::Adopt(newer));
        let held = self.held.locked().take();
        let adopted = Arc::clone(&self.adopted);
        Box::pin(async move {
            if let Some(held) = held {
                let _ = held.await;
            }
            adopted.locked().push(newer);
        })
    }

    fn inherited(&self, newer: i64) -> Inherited {
        self.inherited
            .locked()
            .get(&newer)
            .cloned()
            .unwrap_or_default()
    }

    fn answer_replacement(
        &self,
        earlier: i64,
        newer: i64,
        delete: bool,
    ) -> Work<Result<(), Failure>> {
        self.calls
            .locked()
            .push(Call::Answer(earlier, newer, delete));
        let result = self.failure.locked().take().map_or(Ok(()), Err);
        Box::pin(async move { result })
    }
}
