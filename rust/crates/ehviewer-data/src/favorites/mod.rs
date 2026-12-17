//! The favorite status of galleries: the typed stream of changes and the
//! favorite changes that publish them.

mod changes;

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

use crate::data::Data;
use crate::error::Error;

/// The favorite state of one gallery after a change.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FavoriteStatus {
    /// The gallery.
    pub gallery_id: i64,
    /// The favorite slot: `-2` none, `-1` local, `0..=9` a cloud category.
    pub slot: i32,
    /// The name of the cloud category.
    pub name: Option<String>,
    /// The note of the cloud favorite.
    pub note: Option<String>,
}

impl FavoriteStatus {
    /// The favorite state `gallery` shows.
    #[must_use]
    pub fn of(gallery: &GalleryItemSummary) -> Self {
        Self {
            gallery_id: gallery.gallery_id,
            slot: gallery.favorite_slot,
            name: gallery.favorite_name.clone(),
            note: gallery.favorite_note.clone(),
        }
    }
}

/// A subscription to the favorite status changes published after it was made.
pub struct FavoriteEvents {
    receiver: broadcast::Receiver<FavoriteStatus>,
}

impl FavoriteEvents {
    /// The next change, waiting for it; `None` once the data services are
    /// gone. A subscriber that falls more than 64 changes behind misses the
    /// oldest ones.
    pub async fn next(&mut self) -> Option<FavoriteStatus> {
        loop {
            match self.receiver.recv().await {
                Ok(status) => return Some(status),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    }
}

impl Data {
    /// Subscribes to the favorite status changes published from now on.
    #[must_use]
    pub fn favorite_events(&self) -> FavoriteEvents {
        FavoriteEvents {
            receiver: self.statuses.subscribe(),
        }
    }

    /// Publishes a favorite status: the cached detail page of the gallery
    /// takes its slot, name and note, every subscriber receives it, and the
    /// database stores the slot of the gallery.
    ///
    /// # Errors
    /// The error of the database write; the status is published before it.
    pub fn publish_favorite(&self, status: FavoriteStatus) -> Result<(), Error> {
        if let Some(page) = self.cache().get_mut(&status.gallery_id) {
            let info = &mut Arc::make_mut(page).detail.gallery_info;
            info.favorite_slot = status.slot;
            info.favorite_name.clone_from(&status.name);
            info.favorite_note.clone_from(&status.note);
        }
        let (gallery_id, slot) = (status.gallery_id, status.slot);
        // A send without subscribers is not an error.
        let _ = self.statuses.send(status);
        ehviewer_storage::library::update_favorite_slot(&mut self.database(), gallery_id, slot)?;
        Ok(())
    }
}
