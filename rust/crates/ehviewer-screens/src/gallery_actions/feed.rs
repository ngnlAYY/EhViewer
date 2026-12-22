//! Following the host's changes of the galleries a list shows.

use ehviewer_domain::contracts::GalleryItemSummary;

use crate::env::{Borrowed, DownloadEvent, DownloadFeed, FavoriteChange, FavoriteFeed};

/// A subscription of the host whose values arrive one at a time.
pub(crate) trait Subscription: Send + 'static {
    /// What arrives.
    type Value: Send;

    /// The next value, waiting for it; `None` once none can come.
    fn received(&mut self) -> Borrowed<'_, Option<Self::Value>>;
}

impl Subscription for Box<dyn FavoriteFeed> {
    type Value = FavoriteChange;

    fn received(&mut self) -> Borrowed<'_, Option<FavoriteChange>> {
        self.next()
    }
}

impl Subscription for Box<dyn DownloadFeed> {
    type Value = DownloadEvent;

    fn received(&mut self) -> Borrowed<'_, Option<DownloadEvent>> {
        self.next()
    }
}

/// Waits for the next value of `feed`; the feed goes on with the message
/// `message` makes of both.
pub(crate) async fn feed_next<F: Subscription, M>(
    mut feed: F,
    message: impl FnOnce(F, Option<F::Value>) -> M + Send,
) -> M {
    let value = feed.received().await;
    message(feed, value)
}

/// Copies `change` onto `gallery` when it names it; whether it did.
pub(crate) fn apply_favorite(gallery: &mut GalleryItemSummary, change: &FavoriteChange) -> bool {
    if gallery.gallery_id != change.gallery_id {
        return false;
    }
    gallery.favorite_slot = change.slot;
    gallery.favorite_name.clone_from(&change.name);
    gallery.favorite_note.clone_from(&change.note);
    true
}
