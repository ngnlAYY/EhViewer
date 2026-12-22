//! Letting go of queen references and removing the page files that an archive
//! has made redundant.

use std::sync::Arc;

use ehviewer_spider::{Downloads, Gallery, Mode};
use tokio::sync::watch;

use super::{Held, Manager, blocking};
use crate::archive;
use crate::event::Event;
use crate::library::Library;
use ehviewer_locks::Locked;

impl Manager {
    /// Releases `held` in a task of its own: a stopping queen may fetch
    /// metadata before it writes, and no command waits for that under the gate.
    /// Whoever touches the directory next waits for the task.
    pub(super) fn let_go(self: &Arc<Self>, held: Held) {
        let gallery_id = held.queen.gallery().summary.gallery_id;
        let manager = Arc::clone(self);
        self.occupy(gallery_id, async move { manager.release(held).await });
    }

    /// Runs `work`, which changes the directory of `gallery_id`, in a task of
    /// its own. The gallery is stopping until the task ends.
    fn occupy(self: &Arc<Self>, gallery_id: i64, work: impl Future<Output = ()> + Send + 'static) {
        let (ended, stop) = watch::channel(());
        {
            let mut queue = self.queue.locked();
            queue.stopping.retain(|_, stop| stop.has_changed().is_ok());
            queue.stopping.insert(gallery_id, stop);
        }
        let manager = Arc::clone(self);
        tokio::spawn(async move {
            work.await;
            drop(ended);
            // Tells the followers to look again at what still runs.
            if let Some(item) = manager.library.item(gallery_id) {
                manager.library.emit(&Event::Changed(Arc::new(item)));
            }
        });
    }

    /// Gives the queen reference back and removes the redundant page files
    /// once the queen stops: at once when this was its last reference, else
    /// when the readers that share it have let go.
    pub(super) async fn release(self: &Arc<Self>, held: Held) {
        match self
            .registry
            .release(&held.queen, Mode::Download, held.save_as_cbz)
            .await
        {
            Ok(true) => {
                let library = Arc::clone(&self.library);
                clean(library, held.queen.gallery(), held.save_as_cbz).await;
            }
            Ok(false) => self.clean_when_stopped(held),
            Err(error) => log::warn!("download reference not released: {error}"),
        }
    }

    /// Cleans up after the readers that share the queen of `held`, in a task
    /// that no command waits for.
    pub(super) fn clean_when_stopped(self: &Arc<Self>, held: Held) {
        let manager = Arc::clone(self);
        tokio::spawn(async move {
            held.queen.stopped().await;
            let gallery = held.queen.gallery();
            let gallery_id = gallery.summary.gallery_id;
            // A run takes its queen under the gate, and not while the gallery
            // is stopping, so no run writes into a directory being cleaned.
            let _gate = manager.gate_when_stopped(gallery_id).await;
            // A run that holds a queen cleans up when it lets go of it.
            let running = manager
                .queue
                .locked()
                .current
                .as_ref()
                .is_some_and(|run| run.gallery_id == gallery_id && run.held.is_some());
            if !running {
                let library = Arc::clone(&manager.library);
                manager.occupy(gallery_id, clean(library, gallery, held.save_as_cbz));
            }
        });
    }
}

/// Removes the page files of an archived gallery. A gallery whose archive holds
/// another number of pages keeps them: its update did not finish, and they are
/// in no archive. Failures are logged.
async fn clean(library: Arc<Library>, gallery: Gallery, save_as_cbz: bool) {
    let cleaned = blocking(move || {
        Downloads::directory(library.as_ref(), &gallery.summary, false)
            .map_err(archive::Error::Io)
            .and_then(|directory| {
                directory.map_or(Ok(false), |directory| {
                    let gallery_id = gallery.summary.gallery_id;
                    if save_as_cbz
                        && archive::archived_pages(directory.as_ref(), gallery_id)?
                            != usize::try_from(gallery.summary.page_count).ok()
                    {
                        return Ok(false);
                    }
                    archive::post_archive(directory.as_ref(), gallery_id, save_as_cbz)
                })
            })
    })
    .await;
    let failure: Option<&dyn std::fmt::Display> = match &cleaned {
        Ok(Ok(_)) => None,
        Ok(Err(error)) => Some(error),
        Err(error) => Some(error),
    };
    if let Some(error) = failure {
        log::warn!("archived pages not cleaned up: {error}");
    }
}
