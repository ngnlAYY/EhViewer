//! The answers of the screen's requests.

use ehviewer_thumbnail::request::Request;
use std::sync::Arc;

use super::previews::Landed;
use super::{GalleryDetailModel, Message, Notice};
use crate::env::{DownloadFeed, FavoriteChange, FavoriteFeed};

impl GalleryDetailModel {
    pub(super) fn deliver(&mut self, message: Message) {
        match message {
            Message::Fetched(result) => self.fetched(result),
            Message::Voted(result) => self.voted(result),
            Message::Rated(result) => self.rated(result),
            Message::Cleared => self.notice = Some(Notice::CacheCleared),
            Message::Exported { target, result } => self.exported(&target, result.is_err()),
            Message::DownloadStarted(result) => {
                if let Err(failure) = result {
                    self.notice = Some(Notice::DownloadFailed(failure));
                }
            }
            Message::Previews(landed) => self.previews_landed(landed),
            Message::Note(result) => self.note_fetched(result),
            Message::FavoriteChanged { adding, result } => match result {
                Ok(added) => self.favorite_ended(added, false),
                Err(_) => self.favorite_ended(adding, true),
            },
            Message::Removed(result) => {
                if let Err(failure) = result {
                    self.notice = Some(Notice::RemoveFailed(failure));
                }
            }
            Message::Favorite(feed, change) => self.favorite_feed(feed, change),
            Message::Download(feed, event) => {
                if event.is_some() {
                    self.scope
                        .spawn(&self.slots.download_events, download_next(feed));
                }
            }
            Message::Warmed => {}
            Message::Torrents(result) => self.torrents_read(result),
            Message::Archives(result) => self.archives_read(result),
            Message::ArchiveRequested(result) => self.archive_requested(result),
            Message::ArchiveMetadata(result) => self.archive_metadata_written(result),
        }
        self.settle();
    }

    fn previews_landed(&mut self, landed: Landed) {
        let fresh = self.previews.landed(landed);
        if self.details.preview_settings().aggressive {
            for preview in &fresh {
                self.warm(Request::preview(preview).just_download());
            }
        }
    }

    pub(super) fn warm(&mut self, request: Request) {
        let details = Arc::clone(&self.details);
        self.scope.spawn(&self.slots.warms, async move {
            details.warm(request).await;
            Message::Warmed
        });
    }

    fn favorite_feed(&mut self, feed: Box<dyn FavoriteFeed>, change: Option<FavoriteChange>) {
        let Some(change) = change else { return };
        if change.gallery_id == self.gallery_id
            && let Some(gallery) = self.summary_mut()
        {
            gallery.favorite_slot = change.slot;
            gallery.favorite_name = change.name;
            gallery.favorite_note = change.note;
        }
        self.scope.spawn(&self.slots.favorites, feed_next(feed));
    }
}

/// Waits for the next favorite change; the feed goes on with the message.
pub(super) async fn feed_next(mut feed: Box<dyn FavoriteFeed>) -> Message {
    let change = feed.next().await;
    Message::Favorite(feed, change)
}

/// Waits for the next event of the download manager; the feed goes on with
/// the message, whose delivery redraws the download button.
pub(super) async fn download_next(mut feed: Box<dyn DownloadFeed>) -> Message {
    let event = feed.next().await.map(Box::new);
    Message::Download(feed, event)
}
