//! The earlier downloads a newer version replaces.
//!
//! The user's wish to delete an earlier download once a newer version has
//! finished is stored by [`Versions`]. It is carried out from what the download
//! list holds at that moment, by the rule
//! [`replacement`], so looking
//! again changes nothing. A download that leaves the list takes the wish to
//! delete it along, even when the same gallery is added again.
//!
//! A wish holds the time its download was added, which no restart, label or
//! order of the download changes, and deletes only the download listed with
//! that time. So a gallery added again, or imported from its directory, stays
//! even when the process ends before the removal is handled or written. A
//! backup import puts a download back with its time: after one, a wish whose
//! removal never reached the file is carried out.
//!
//! The wishes are looked at once the download list is prepared, when one is
//! stored, and when a download ends or leaves the list, in every process that
//! has the services, with or without a screen.

mod judge;

pub use judge::Judgements;

use std::collections::HashSet;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard};

use ehviewer_data::Error;
use ehviewer_data::versions::Versions;
use ehviewer_domain::gallery_versions::{Replacement, replacement};
use ehviewer_download::{Event, Manager};
use ehviewer_locks::Locked;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::spawn_blocking;

/// What carries out the stored wishes.
pub struct Replacements {
    manager: Arc<Manager>,
    versions: Versions,
    /// Held while a wish is stored, forgotten or carried out, so a download
    /// is never deleted for a wish that was withdrawn before.
    gate: tokio::sync::Mutex<()>,
    removals: Mutex<Removals>,
}

/// The removals from the download list, read ahead of the events that are
/// followed, so a wish is never judged by events still waiting their turn.
struct Removals {
    events: UnboundedReceiver<Event>,
    /// The removed galleries whose wishes are still to be forgotten.
    gone: HashSet<i64>,
}

impl Replacements {
    pub(in crate::services) fn new(manager: Arc<Manager>, versions: Versions) -> Arc<Self> {
        let removals = Removals {
            events: manager.library().subscribe(),
            gone: HashSet::new(),
        };
        Arc::new(Self {
            manager,
            versions,
            gate: tokio::sync::Mutex::new(()),
            removals: Mutex::new(removals),
        })
    }

    /// Stores what the user chose about the download of `earlier` once
    /// `newer` has finished, and carries a wish to delete it out at once when
    /// it already has. A deletion that is under way ends first.
    ///
    /// # Errors
    /// The errors of [`Versions::set_wish`] and [`Versions::clear_wish`];
    /// [`Error::Interrupted`] when the runtime ends first. A deletion that
    /// fails is no error: the wish stays.
    pub async fn answer(&self, earlier: i64, newer: i64, delete: bool) -> Result<(), Error> {
        {
            let _gate = self.gate.lock().await;
            // A removal from before this answer says nothing about it.
            self.forget_removed().await;
            // There is nothing to delete of a gallery that is not listed.
            let added = delete.then(|| self.added(earlier)).flatten();
            let versions = self.versions.clone();
            spawn_blocking(move || match added {
                Some(added) => versions.set_wish(earlier, newer, added),
                None => versions.clear_wish(earlier),
            })
            .await
            .map_err(|_| Error::Interrupted)??;
        }
        if delete {
            self.settle(|wish| wish == (earlier, newer)).await;
        }
        Ok(())
    }

    /// Carries out the wishes once `loaded` says the download list is
    /// complete, then follows `events` until they end. The store's file is
    /// read at once, off the async workers.
    pub(in crate::services) async fn follow(
        &self,
        loaded: impl Future<Output = ()>,
        mut events: UnboundedReceiver<Event>,
    ) {
        let versions = self.versions.clone();
        if spawn_blocking(move || versions.wishes()).await.is_err() {
            log::error!("gallery versions were not read");
        }
        loaded.await;
        self.settle(|_| true).await;
        while let Some(event) = events.recv().await {
            self.observe(&event).await;
        }
    }

    async fn observe(&self, event: &Event) {
        // Read with every event, so they do not pile up.
        drop(self.removals());
        let gallery_id = match event {
            Event::Finished(item) => item.gid(),
            // A download that left the list takes the wish to delete it along:
            // adding it again is not asking for that.
            Event::Removed(item) => {
                let gallery_id = item.gid();
                if self
                    .versions
                    .wishes()
                    .iter()
                    .any(|wish| wish.0 == gallery_id)
                {
                    let _gate = self.gate.lock().await;
                    self.forget_removed().await;
                }
                gallery_id
            }
            _ => return,
        };
        self.settle(|wish| wish.1 == gallery_id).await;
    }

    /// Carries out those of the stored wishes `(earlier, newer)` that `due`
    /// names, oldest first, then writes what an earlier write left unwritten.
    async fn settle(&self, due: impl Fn((i64, i64)) -> bool) {
        let wishes = self.versions.wishes().into_iter();
        for wish in wishes.filter(|wish| due((wish.0, wish.1))) {
            // Taken for each wish, so an answer does not wait for all of them.
            let _gate = self.gate.lock().await;
            self.forget_removed().await;
            // An answer or a removal may have come in between.
            if !self.versions.wishes().contains(&wish) {
                continue;
            }
            let (earlier, newer, added) = wish;
            // The download the wish is about may be gone, and another one of
            // the same gallery listed.
            let decision = if self.added(earlier) == Some(added) {
                self.replacement_by(newer)
            } else {
                Replacement::Drop
            };
            match decision {
                Replacement::Wait => continue,
                Replacement::Delete => {
                    // Stopping the earlier download takes time, in which
                    // either download can be removed or restarted.
                    let deleted = self
                        .manager
                        .delete_download_if(earlier, true, || self.still_replaces(wish))
                        .await;
                    match deleted {
                        Ok(true) => {}
                        Ok(false) => continue,
                        Err(error) => {
                            log::error!("earlier download not deleted: {error}");
                            continue;
                        }
                    }
                }
                Replacement::Drop => {}
            }
            self.forget(earlier).await;
        }
        let versions = self.versions.clone();
        flushed(spawn_blocking(move || versions.flush()).await);
    }

    /// When the listed download of `gallery_id` was added.
    fn added(&self, gallery_id: i64) -> Option<i64> {
        let library = self.manager.library();
        library.with_item(gallery_id, |item| item.time)
    }

    /// What the state of the newer download says about the earlier one.
    fn replacement_by(&self, newer: i64) -> Replacement {
        let library = self.manager.library();
        replacement(library.with_item(newer, |item| item.state))
    }

    /// Whether the earlier download is still to be deleted: it has not left
    /// the list since its wish was read, and the newer one is still finished.
    fn still_replaces(&self, (earlier, newer, added): (i64, i64, i64)) -> bool {
        !self.removals().gone.contains(&earlier)
            && self.added(earlier) == Some(added)
            && self.replacement_by(newer) == Replacement::Delete
    }

    /// The removals, with every one reported so far.
    fn removals(&self) -> MutexGuard<'_, Removals> {
        let mut removals = self.removals.locked();
        while let Ok(event) = removals.events.try_recv() {
            if let Event::Removed(item) = event {
                removals.gone.insert(item.gid());
            }
        }
        removals
    }

    /// Forgets the wishes to delete the downloads that left the list; the
    /// caller holds the gate.
    async fn forget_removed(&self) {
        let gone = mem::take(&mut self.removals().gone);
        for (earlier, ..) in self.versions.wishes() {
            if gone.contains(&earlier) {
                self.forget(earlier).await;
            }
        }
    }

    /// Forgets the wish about `earlier`; the caller holds the gate.
    async fn forget(&self, earlier: i64) {
        let versions = self.versions.clone();
        flushed(spawn_blocking(move || versions.clear_wish(earlier)).await);
    }
}

/// Logs a write of the store that failed; a later one writes the same content.
fn flushed(written: Result<Result<(), Error>, tokio::task::JoinError>) {
    match written {
        Ok(Ok(())) => {}
        Ok(Err(error)) => log::error!("gallery versions: {error}"),
        Err(error) => log::error!("gallery versions: {error}"),
    }
}

#[cfg(test)]
mod tests;
