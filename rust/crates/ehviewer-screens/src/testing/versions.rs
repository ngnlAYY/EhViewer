use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};
use ehviewer_locks::Locked;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use crate::env::{
    Borrowed, CheckFeed, CheckScope, CheckStep, Failure, Inherited, JudgeError, Versions, Work,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    Check(CheckScope),
    Follow(i64, i64),
    Adopt(i64),
    Answer(i64, i64, bool),
    Summary(i64),
    Remember(bool),
    CheckedAutomatically,
}

/// One judgement that was asked for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Asked {
    pub newer: i64,
    pub pages: Option<usize>,
    pub known: Vec<i32>,
    pub depth: Depth,
}

/// The answer a test sends for one judgement or summary.
type Answering<T, E = Failure> = Mutex<VecDeque<oneshot::Receiver<Result<T, E>>>>;

/// The answers that are expected, in order; a call beyond them never ends.
fn scripted<T: Send + 'static, E: Send + 'static>(queue: &Answering<T, E>) -> Work<Result<T, E>> {
    let answer = queue.locked().pop_front();
    Box::pin(async move {
        match answer {
            Some(answer) => answer.await.expect("an answer"),
            None => std::future::pending().await,
        }
    })
}

fn expect<T, E>(queue: &Answering<T, E>) -> oneshot::Sender<Result<T, E>> {
    let (sender, receiver) = oneshot::channel();
    queue.locked().push_back(receiver);
    sender
}

pub(crate) fn key(gallery_id: i64) -> VersionKey {
    VersionKey {
        gallery_id,
        token: format!("token{gallery_id}"),
    }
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
    /// The newest version of those the test names one for; the others have
    /// their identifier plus 100.
    pub newest: Mutex<HashMap<i64, i64>>,
    /// The earlier downloads of each gallery.
    pub earlier: Mutex<HashMap<i64, Vec<i64>>>,
    /// The remembered answer of the update dialog.
    pub delete_earlier: Mutex<bool>,
    /// Whether the automatic check is due.
    pub due: Mutex<bool>,
    summaries: Answering<GalleryItemSummary>,
    judgements: Answering<Reuse, JudgeError>,
    asked: Mutex<Vec<Asked>>,
    /// The judgements whose work was dropped or ran to its end.
    pub ended: Arc<Mutex<Vec<i64>>>,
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

/// Records that a judgement's work is over, however it ended.
struct Ended(Arc<Mutex<Vec<i64>>>, i64);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.locked().push(self.1);
    }
}

impl ScriptedVersions {
    /// Expects one summary of a newer gallery.
    pub(crate) fn expect_summary(&self) -> oneshot::Sender<Result<GalleryItemSummary, Failure>> {
        expect(&self.summaries)
    }

    /// Expects one judgement.
    pub(crate) fn expect_judgement(&self) -> oneshot::Sender<Result<Reuse, JudgeError>> {
        expect(&self.judgements)
    }

    /// The judgements asked for so far.
    pub(crate) fn asked(&self) -> Vec<Asked> {
        self.asked.locked().clone()
    }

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
    fn newer(&self, galleries: &[i64]) -> HashMap<i64, VersionKey> {
        let newer = self.newer.locked();
        let newest = self.newest.locked();
        galleries
            .iter()
            .filter_map(|&gallery| {
                let named = newest.get(&gallery).copied();
                let of = named.or_else(|| newer.contains(&gallery).then(|| gallery + 100))?;
                Some((gallery, key(of)))
            })
            .collect()
    }

    fn earlier_downloads(&self, gallery_id: i64) -> Vec<i64> {
        self.earlier
            .locked()
            .get(&gallery_id)
            .cloned()
            .unwrap_or_default()
    }

    fn newest_summary(&self, newer: VersionKey) -> Work<Result<GalleryItemSummary, Failure>> {
        self.calls.locked().push(Call::Summary(newer.gallery_id));
        scripted(&self.summaries)
    }

    fn judge(
        &self,
        newer: VersionKey,
        pages: Option<usize>,
        known: BTreeMap<i32, String>,
        depth: Depth,
    ) -> Work<Result<Reuse, JudgeError>> {
        self.asked.locked().push(Asked {
            newer: newer.gallery_id,
            pages,
            known: known.into_keys().collect(),
            depth,
        });
        let ended = Ended(Arc::clone(&self.ended), newer.gallery_id);
        let answer = scripted(&self.judgements);
        Box::pin(async move {
            let _ended = ended;
            answer.await
        })
    }

    fn delete_earlier_answer(&self) -> bool {
        *self.delete_earlier.locked()
    }

    fn set_delete_earlier_answer(&self, delete: bool) {
        self.calls.locked().push(Call::Remember(delete));
        *self.delete_earlier.locked() = delete;
    }

    fn automatic_check_due(&self) -> bool {
        *self.due.locked()
    }

    fn automatic_check_done(&self) {
        self.calls.locked().push(Call::CheckedAutomatically);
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
