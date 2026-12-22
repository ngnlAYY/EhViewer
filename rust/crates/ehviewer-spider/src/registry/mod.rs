//! One queen per gallery, shared by the readers and the download of the gallery.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::config::{Services, Source};
use crate::error::Error;
use crate::event::Mode;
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
        let queen = Arc::clone(
            self.queens
                .locked()
                .entry(gallery.summary.gallery_id)
                .or_insert_with(|| {
                    Queen::new(self.services.clone(), Arc::clone(&self.source), gallery)
                }),
        );
        queen.acquire(mode)?;
        let updating = Arc::clone(&queen);
        tokio::spawn(async move { updating.update_mode().await });
        Ok(queen)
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
        if queen.release(mode)? {
            let gid = queen.gallery().summary.gallery_id;
            {
                let mut queens = self.queens.locked();
                if queens
                    .get(&gid)
                    .is_some_and(|known| Arc::ptr_eq(known, queen))
                {
                    queens.remove(&gid);
                }
            }
            queen.stop(save_as_cbz).await;
            Ok(true)
        } else {
            let updating = Arc::clone(queen);
            tokio::spawn(async move { updating.update_mode().await });
            Ok(false)
        }
    }
}
