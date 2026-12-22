//! One queen per gallery, shared by the readers and the download of the gallery.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ehviewer_net::cache_keys::image_key;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::config::{Services, Source};
use crate::error::Error;
use crate::event::{Event, Mode};
use crate::gallery::Gallery;
use crate::queen::Queen;
use ehviewer_locks::Locked;

/// The queens of the galleries in use.
pub struct Registry {
    services: Services,
    source: Source,
    queens: Mutex<HashMap<i64, Arc<Queen>>>,
}

impl Registry {
    /// A registry whose every new queen reads its settings from `source`
    /// when it is created and keeps following it as [`Queen::new`]
    /// does.
    #[must_use]
    pub fn new(services: Services, source: Source) -> Self {
        Self {
            services,
            source,
            queens: Mutex::new(HashMap::new()),
        }
    }

    /// The queen of `gallery`, created if none exists, with one more
    /// reference of `mode`. Must be called inside a Tokio runtime.
    ///
    /// # Errors
    /// [`Error::DownloadHeld`] when the gallery is already being downloaded
    /// and `mode` is [`Mode::Download`].
    pub fn obtain(&self, gallery: Gallery, mode: Mode) -> Result<Arc<Queen>, Error> {
        let queen = self.acquire(gallery, mode)?;
        update_mode(&queen);
        Ok(queen)
    }

    /// As [`Registry::obtain`], with the queen's events from before the
    /// reference is applied: a download whose pages are all stored ends at
    /// once, and a later [`Queen::subscribe`] could miss that.
    ///
    /// # Errors
    /// As [`Registry::obtain`].
    pub fn obtain_followed(
        &self,
        gallery: Gallery,
        mode: Mode,
    ) -> Result<(Arc<Queen>, UnboundedReceiver<Event>), Error> {
        let queen = self.acquire(gallery, mode)?;
        let events = queen.subscribe();
        update_mode(&queen);
        Ok((queen, events))
    }

    /// The queen of `gallery` with one more reference of `mode`, which is not
    /// applied yet.
    fn acquire(&self, gallery: Gallery, mode: Mode) -> Result<Arc<Queen>, Error> {
        // The reference is taken under the map's lock, so no release removes
        // the queen in between.
        let mut queens = self.queens.locked();
        let queen = queens.entry(gallery.summary.gallery_id).or_insert_with(|| {
            Queen::new(self.services.clone(), Arc::clone(&self.source), gallery)
        });
        queen.acquire(mode)?;
        Ok(Arc::clone(queen))
    }

    /// Removes the cached images of the first `pages` pages of a gallery,
    /// whether or not a queen serves it.
    pub fn clear_cache(&self, gallery_id: i64, pages: i32) {
        for index in 0..pages {
            self.services
                .image_cache
                .remove(&image_key(gallery_id, index));
        }
    }

    /// Gives back a reference taken with [`Registry::obtain`]. The last
    /// reference stops the queen; a later `obtain` makes a new one. The
    /// result tells whether the queen was stopped. `save_as_cbz` tells the
    /// stopping queen that archives are enabled, so it leaves an archived
    /// download directory as it is.
    ///
    /// # Errors
    /// [`Error::NotHeld`] when the queen holds no reference of `mode`.
    pub async fn release(
        &self,
        queen: &Arc<Queen>,
        mode: Mode,
        save_as_cbz: bool,
    ) -> Result<bool, Error> {
        let gid = queen.gallery().summary.gallery_id;
        let last = {
            let mut queens = self.queens.locked();
            let last = queen.release(mode)?;
            if last
                && queens
                    .get(&gid)
                    .is_some_and(|known| Arc::ptr_eq(known, queen))
            {
                queens.remove(&gid);
            }
            last
        };
        if last {
            queen.stop(save_as_cbz).await;
            Ok(true)
        } else {
            update_mode(queen);
            Ok(false)
        }
    }
}

/// Applies the references of `queen` in a task of its own.
fn update_mode(queen: &Arc<Queen>) {
    let updating = Arc::clone(queen);
    tokio::spawn(async move { updating.update_mode().await });
}
