//! The messages of the screen's work and the manager's events.

use super::{DownloadsModel, Message, Notice, cards};
use crate::env::{DownloadEvent, DownloadFeed, DownloadItem, Failure};

impl DownloadsModel {
    /// Takes a message of the screen's work; `true` when it changed what the
    /// screen shows.
    pub(super) fn deliver(&mut self, message: Message) -> bool {
        match message {
            Message::Ready => {
                self.reload();
                true
            }
            Message::Event(feed, event) => {
                let Some(event) = event else { return false };
                self.scope.spawn(&self.slots.events, feed_next(feed));
                self.event(*event)
            }
            Message::Done(result) => {
                let failure = result.err();
                let failed = failure.is_some();
                if let Some(failure) = failure {
                    self.notice = Some(Notice::Failed(failure));
                }
                failed
            }
            Message::Suggestions(loaded) => {
                self.suggestions_loaded(loaded);
                true
            }
            Message::Written => false,
        }
    }

    /// Takes an event of the manager; `true` when it changed what the screen
    /// shows.
    fn event(&mut self, event: DownloadEvent) -> bool {
        match event {
            DownloadEvent::Fatal(fatal) => {
                self.notice = Some(Notice::Fatal(Failure::of(fatal.key(), fatal.to_string())));
                true
            }
            DownloadEvent::Progress(item) => self.replace(item) == Some(true),
            DownloadEvent::Changed(item) => self.replace(item).unwrap_or_else(|| {
                self.reload();
                true
            }),
            DownloadEvent::Started(_)
            | DownloadEvent::Finished(_)
            | DownloadEvent::Cancelled(_)
            | DownloadEvent::Removed(_) => {
                self.reload();
                true
            }
        }
    }

    /// Takes over `item` where its download stands in the list and draws its
    /// card again; whether a card changed. `None` when the list does not hold
    /// the download or `item` orders or filters differently: the list has to
    /// be read again.
    fn replace(&mut self, item: DownloadItem) -> Option<bool> {
        let gid = item.gid();
        let stored = self
            .items
            .iter_mut()
            .find(|stored| stored.gid() == gid)
            .filter(|stored| stored.listed_like(&item))?;
        *stored = item;
        let Some(card) = self
            .cards
            .iter_mut()
            .find(|card| card.gallery.gallery_id == gid)
        else {
            return Some(false);
        };
        let drawn = cards::card(
            stored,
            self.downloads.options().japanese_title,
            self.lists.ex_hentai(),
            self.selected.contains(&gid),
            &self.reads,
        );
        let changed = *card != drawn;
        *card = drawn;
        Some(changed)
    }
}

/// Waits for the next event; the feed goes on with the message.
pub(super) async fn feed_next(mut feed: Box<dyn DownloadFeed>) -> Message {
    let event = feed.next().await.map(Box::new);
    Message::Event(feed, event)
}
