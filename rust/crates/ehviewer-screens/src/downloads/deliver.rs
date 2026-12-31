//! The messages of the screen's work and the manager's events.

use std::sync::Arc;

use ehviewer_domain::download::DownloadState;

use super::{DownloadsModel, Message, Notice, cards};
use crate::env::{DownloadEvent, DownloadItem, Failure};
use crate::search_bar::Answered;

impl DownloadsModel {
    /// Takes a message of the screen's work; `true` when it changed what the
    /// screen shows.
    pub(super) fn deliver(&mut self, message: Message) -> bool {
        match message {
            Message::Ready => {
                self.reload();
                self.check_when_due();
                true
            }
            Message::Event(mut feed, event) => {
                let Some(event) = event else { return false };
                let mut events = vec![*event];
                events.extend(std::iter::from_fn(|| feed.try_next()));
                self.follow(feed);
                self.events(events)
            }
            Message::Done(result) => {
                let failure = result.err();
                let failed = failure.is_some();
                if let Some(failure) = failure {
                    self.notice = Some(Notice::Failed(failure));
                }
                failed
            }
            Message::Bar(Answered::Suggestions(loaded)) => {
                self.suggestions_loaded(loaded);
                true
            }
            Message::Bar(Answered::Written) => false,
        }
    }

    /// Takes the events of the manager that waited, reading the list at most
    /// once; `true` when they changed what the screen shows.
    fn events(&mut self, events: Vec<DownloadEvent>) -> bool {
        let (mut changed, mut stale) = (false, false);
        for event in events {
            match event {
                DownloadEvent::Fatal(fatal) => {
                    self.notice = Some(Notice::Fatal(Failure::of(fatal.key(), fatal.to_string())));
                    changed = true;
                }
                // The `Changed` that follows each of these says what moved.
                DownloadEvent::Progress(_)
                | DownloadEvent::Started(_)
                | DownloadEvent::Finished(_)
                | DownloadEvent::Cancelled(_) => {}
                DownloadEvent::Changed(item) => {
                    if !stale {
                        match self.replace(item) {
                            Some(redrawn) => changed |= redrawn,
                            None => stale = true,
                        }
                    }
                }
                DownloadEvent::Removed(_) => stale = true,
            }
        }
        if stale {
            self.reload();
        }
        changed || stale
    }

    /// Takes over `item` where its download stands in the list and draws its
    /// card again; whether a card changed. `None` when the list does not hold
    /// the download or `item` orders or filters differently: the list has to
    /// be read again.
    fn replace(&mut self, item: Arc<DownloadItem>) -> Option<bool> {
        let gid = item.gid();
        let pill = self.pill(gid);
        // No sort orders by the state. It moves a download only through the
        // state filter, and an invalid one does not count as listed for the
        // newer versions.
        let by_state = self.filter.state.is_some();
        let stored = self
            .items
            .iter_mut()
            .find(|stored| stored.gid() == gid)
            .filter(|stored| {
                stored.listed_like(&item)
                    && (stored.state == item.state
                        || !by_state
                            && stored.state != DownloadState::Invalid
                            && item.state != DownloadState::Invalid)
            })?;
        *stored = Arc::unwrap_or_clone(item);
        let Some((index, card)) = self
            .cards
            .iter_mut()
            .enumerate()
            .find(|(_, card)| card.gallery.gallery_id == gid)
        else {
            return Some(false);
        };
        let drawn = cards::card(
            stored,
            self.options.japanese_title,
            self.lists.ex_hentai(),
            self.selected.contains(&gid),
            &self.reads,
            pill,
        );
        let changed = *card != drawn;
        if changed {
            *card = drawn;
            self.changes.changed(index);
        }
        Some(changed)
    }
}
