//! Updates to newer versions: what the cards say of them, the judging of the
//! marked cards, the quiet check after a day and the update dialog.

use std::collections::{BTreeMap, HashMap, HashSet};

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};

use super::DownloadsModel;
use super::view::{Layout, Pill};
use crate::env::{CheckScope, JudgeError};
use crate::scope::{Scope, Slot};

/// The verdict about one card's newer version; `None` when it could not be
/// judged, which is not tried again.
pub(super) struct Verdict {
    pub newer: VersionKey,
    pub reuse: Option<Reuse>,
}

/// The judgement in flight; dropping it aborts it.
struct Judging {
    gallery_id: i64,
    newer: VersionKey,
    work: Scope<Result<Reuse, JudgeError>>,
}

/// What judging the marked cards has come to.
#[derive(Default)]
pub(super) struct Judgements {
    verdicts: HashMap<i64, Verdict>,
    running: Option<Judging>,
    /// The site or the connection failed a judgement, so no further card is
    /// judged while this screen is open.
    stopped: bool,
}

/// How the automatic check that runs shows itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Automatic {
    /// No strip and no notice.
    Quiet,
    /// The menu asked for a check meanwhile.
    Visible,
}

const fn busy(state: DownloadState) -> bool {
    matches!(state, DownloadState::Waiting | DownloadState::Downloading)
}

impl DownloadsModel {
    /// Reads which of the shown downloads have a newer version that is not
    /// among the downloads.
    pub(super) fn read_newer(&mut self) {
        self.newer = self.versions.newer(&self.shown);
        if !self.newer.is_empty() {
            let listed: HashSet<i64> = self
                .items
                .iter()
                .filter(|item| item.state != DownloadState::Invalid)
                .map(crate::env::DownloadItem::gid)
                .collect();
            self.newer
                .retain(|_, newer| !listed.contains(&newer.gallery_id));
        }
    }

    pub(super) fn pill(&self, gallery_id: i64) -> Option<Pill> {
        let newer = self.newer.get(&gallery_id)?;
        let reuse = self
            .judgements
            .verdicts
            .get(&gallery_id)
            .filter(|verdict| verdict.newer == *newer)
            .and_then(|verdict| verdict.reuse);
        Some(match reuse {
            None => Pill::Available,
            Some(Reuse::Incremental { .. }) => Pill::Incremental,
            Some(Reuse::Full { .. }) => Pill::Full,
        })
    }

    /// Gives the cards what they say now and marks those that changed.
    fn redraw_pills(&mut self) {
        for index in 0..self.cards.len() {
            let pill = self.pill(self.cards[index].gallery.gallery_id);
            if self.cards[index].newer != pill {
                self.cards[index].newer = pill;
                self.changes.changed(index);
                self.base.bump();
            }
        }
    }

    /// Reads the newer versions again and marks the cards that changed.
    pub(super) fn refresh_marks(&mut self) {
        self.read_newer();
        self.redraw_pills();
    }

    /// Takes the judgement and the dialog's result that arrived, stops a
    /// judgement whose card is gone or changed, and starts the next one.
    pub(super) fn pump_updates(&mut self) {
        if let Some(judging) = &mut self.judgements.running
            && let Some(answer) = judging.work.try_next()
            && let Some(judging) = self.judgements.running.take()
        {
            self.judgements.stopped |= matches!(answer, Err(JudgeError::Site(_)));
            let verdict = Verdict {
                newer: judging.newer,
                reuse: answer.ok(),
            };
            self.judgements.verdicts.insert(judging.gallery_id, verdict);
            self.redraw_pills();
        }
        if let Some(judged) = self.update.pump() {
            let verdict = Verdict {
                newer: judged.newer,
                reuse: Some(judged.reuse),
            };
            self.judgements.verdicts.insert(judged.earlier, verdict);
            self.redraw_pills();
        }
        self.judge_next();
    }

    /// Judges the marked cards one after the other, with the quick depth, in
    /// the layout whose cards say the verdict. A download that waits or runs
    /// is judged once it has stopped.
    fn judge_next(&mut self) {
        // The pages a running download holds are about to change.
        let mut forgot = false;
        // All downloads: a filter may not show one that runs.
        for item in &self.items {
            if busy(item.state) {
                forgot |= self.judgements.verdicts.remove(&item.gid()).is_some();
            }
        }
        if forgot {
            self.redraw_pills();
        }
        if let Some(judging) = &self.judgements.running {
            let wanted = self.newer.get(&judging.gallery_id) == Some(&judging.newer)
                && self
                    .cards
                    .iter()
                    .any(|card| card.gallery.gallery_id == judging.gallery_id && !busy(card.state));
            if wanted {
                return;
            }
            self.judgements.running = None;
        }
        if self.judgements.stopped || self.restoring || self.layout() == Layout::Grid {
            return;
        }
        let next = self.cards.iter().find_map(|card| {
            let gallery_id = card.gallery.gallery_id;
            let newer = self.newer.get(&gallery_id)?;
            let judged = self
                .judgements
                .verdicts
                .get(&gallery_id)
                .is_some_and(|verdict| verdict.newer == *newer);
            (!busy(card.state) && !judged).then(|| (gallery_id, newer.clone()))
        });
        let Some((gallery_id, newer)) = next else {
            return;
        };
        let asked = self
            .versions
            .judge(newer.clone(), None, BTreeMap::new(), Depth::Quick);
        let mut work = Scope::new(self.handle.clone());
        let _ = work.spawn(&Slot::default(), asked);
        self.judgements.running = Some(Judging {
            gallery_id,
            newer,
            work,
        });
    }

    /// Checks every download quietly when the last complete automatic check
    /// is a day old.
    pub(super) fn check_when_due(&mut self) {
        if !self.versions.automatic_check_due() {
            return;
        }
        let galleries: Vec<(i64, String)> = self
            .items
            .iter()
            .filter(|item| item.state != DownloadState::Invalid)
            .map(|item| (item.gid(), item.gallery.token.clone()))
            .collect();
        if !galleries.is_empty() {
            self.check.start(CheckScope::Galleries(galleries));
            self.automatic = Some(Automatic::Quiet);
        }
    }

    /// The pill of the card of `gallery_id` was tapped: opens the update
    /// dialog, unless cards are being selected.
    pub fn open_update(&mut self, gallery_id: i64) {
        if !self.selected.is_empty() || self.dialog.is_some() {
            return;
        }
        if let Some(newer) = self.newer.get(&gallery_id) {
            self.update.open(gallery_id, newer.clone(), BTreeMap::new());
        }
    }

    /// Closes the update dialog when its download left the list.
    pub(super) fn close_stale_update(&mut self) {
        if let Some(earlier) = self.update.earlier()
            && !self.items.iter().any(|item| item.gid() == earlier)
        {
            self.update.close();
        }
    }
}
