//! The commands of the queue and their serialisation.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::{
    DownloadCommand, DownloadEntry, DownloadQueuePlan, DownloadQueueSnapshot, DownloadState,
    recover_download_queue,
};

use super::{Manager, blocking, stopped};
use crate::error::Error;
use crate::event::Event;
use crate::item::Item;
use ehviewer_locks::Locked;

/// How the running download ended.
pub(super) struct Completion {
    pub(super) gallery_id: i64,
    pub(super) finished: i32,
    pub(super) downloaded: i32,
    pub(super) total: i32,
    pub(super) failed: bool,
}

impl Manager {
    /// Adds `gallery` to the list under `label` when it is not there, then
    /// starts it: it runs at once when nothing else does, and waits
    /// otherwise.
    ///
    /// # Errors
    /// The error of the database, of the settings or of the queue.
    pub async fn start_download(
        self: &Arc<Self>,
        gallery: &GalleryItemSummary,
        label: Option<&str>,
    ) -> Result<(), Error> {
        let _gate = self.gate.lock().await;
        let manager = Arc::clone(self);
        let summary = gallery.clone();
        let label = label.map(str::to_owned);
        let (gid, inserted) = blocking(move || -> Result<(i64, bool), Error> {
            manager.recover_orphans()?;
            let gid = summary.gallery_id;
            let inserted = !manager.library.contains(gid);
            if inserted {
                let dirname = manager.library.dirname(&summary)?;
                let item = Item::new(&summary, dirname, label, manager.library.now_millis());
                manager.library.insert(item)?;
            } else {
                manager.library.update_pages(gid, summary.page_count)?;
            }
            Ok((gid, inserted))
        })
        .await??;
        let plan = match self.plan(DownloadCommand::StartOne { gallery_id: gid }) {
            Ok(plan) => plan,
            Err(error) => {
                if inserted {
                    self.library.discard(gid);
                }
                return Err(error);
            }
        };
        // A plan only updates stored rows, so a new download is stored first,
        // and one that cannot be stored leaves the list.
        if inserted {
            let library = Arc::clone(&self.library);
            if let Err(error) = blocking(move || library.persist_listed(gid))
                .await
                .flatten()
            {
                self.library.discard(gid);
                return Err(error);
            }
        }
        self.apply(plan, None).await?;
        if inserted && let Some(item) = self.library.item(gid) {
            let library = Arc::clone(&self.library);
            blocking(move || library.record_history(&item)).await??;
        }
        Ok(())
    }

    /// Starts the selected downloads that are idle, finished or failed, in
    /// the order given.
    ///
    /// # Errors
    /// As [`Manager::start_download`], and a gallery given twice.
    pub async fn start_range(self: &Arc<Self>, gallery_ids: &[i64]) -> Result<(), Error> {
        self.run(DownloadCommand::StartRange {
            gallery_ids: gallery_ids.to_vec(),
        })
        .await
    }

    /// Starts every download that is idle or failed, in list order.
    ///
    /// # Errors
    /// As [`Manager::start_download`].
    pub async fn start_all(self: &Arc<Self>) -> Result<(), Error> {
        self.run(DownloadCommand::StartAll).await
    }

    /// Stops a running or waiting download; the next waiting one starts.
    ///
    /// # Errors
    /// As [`Manager::start_download`].
    pub async fn stop_download(self: &Arc<Self>, gallery_id: i64) -> Result<(), Error> {
        self.run(DownloadCommand::StopOne { gallery_id }).await
    }

    /// Stops the selected running or waiting downloads; the next waiting one
    /// starts.
    ///
    /// # Errors
    /// As [`Manager::start_range`].
    pub async fn stop_range(self: &Arc<Self>, gallery_ids: &[i64]) -> Result<(), Error> {
        self.run(DownloadCommand::StopRange {
            gallery_ids: gallery_ids.to_vec(),
        })
        .await
    }

    /// Stops the running download and empties the waiting queue.
    ///
    /// # Errors
    /// As [`Manager::start_download`].
    pub async fn stop_all(self: &Arc<Self>) -> Result<(), Error> {
        self.run(DownloadCommand::StopAll).await
    }

    /// Stops a download and removes it from the list; with `delete_files`,
    /// its directory goes too. A gallery that is not in the list changes
    /// nothing.
    ///
    /// # Errors
    /// As [`Manager::start_download`], and any failure to delete the files.
    pub async fn delete_download(
        self: &Arc<Self>,
        gallery_id: i64,
        delete_files: bool,
    ) -> Result<(), Error> {
        self.delete_download_if(gallery_id, delete_files, || true)
            .await?;
        Ok(())
    }

    /// As [`Manager::delete_download`], for as long as `wanted` holds;
    /// whether the download was still to be removed. Waiting for the download
    /// to stop lets other commands run, so `wanted` is asked each time the
    /// manager is ready to go on, and no command runs between the last answer
    /// and the removal. A download already stopped stays so when the answer
    /// turns to no. `wanted` must not wait for the manager.
    ///
    /// # Errors
    /// As [`Manager::delete_download`].
    pub async fn delete_download_if(
        self: &Arc<Self>,
        gallery_id: i64,
        delete_files: bool,
        wanted: impl Fn() -> bool,
    ) -> Result<bool, Error> {
        let stop = || DownloadCommand::StopOne { gallery_id };
        let Some(_gate) = self.stop_for_removal(&[gallery_id], stop, wanted).await? else {
            return Ok(false);
        };
        let library = Arc::clone(&self.library);
        blocking(move || -> Result<(), Error> {
            for item in library.remove(&[gallery_id])? {
                if delete_files {
                    library.remove_files(&item)?;
                }
            }
            Ok(())
        })
        .await??;
        Ok(true)
    }

    /// Stops the selected downloads and removes them from the list; their
    /// files stay.
    ///
    /// # Errors
    /// As [`Manager::start_range`].
    pub async fn delete_range(self: &Arc<Self>, gallery_ids: &[i64]) -> Result<(), Error> {
        let stop = || DownloadCommand::StopRange {
            gallery_ids: gallery_ids.to_vec(),
        };
        let _gate = self.stop_for_removal(gallery_ids, stop, || true).await?;
        let library = Arc::clone(&self.library);
        let ids = gallery_ids.to_vec();
        blocking(move || library.remove(&ids)).await??;
        Ok(())
    }

    /// Deletes the files of `item`, a download removed from the list. A gallery
    /// that is in the list again keeps them.
    ///
    /// # Errors
    /// Any failure to delete the files.
    pub async fn delete_files(&self, item: &Item) -> Result<(), Error> {
        let _gate = self.gate.lock().await;
        let library = Arc::clone(&self.library);
        let item = item.clone();
        blocking(move || {
            if library.contains(item.gid()) {
                return Ok(());
            }
            library.remove_files(&item)
        })
        .await?
    }

    /// Stops the downloads of `gallery_ids` with `stop` and returns the gate
    /// once none of their queens is still stopping, so that their directories
    /// can be removed. `None`, with nothing further stopped, once `wanted`
    /// answers no.
    async fn stop_for_removal(
        self: &Arc<Self>,
        gallery_ids: &[i64],
        stop: impl Fn() -> DownloadCommand,
        wanted: impl Fn() -> bool,
    ) -> Result<Option<tokio::sync::MutexGuard<'_, ()>>, Error> {
        loop {
            let gate = self.gate.lock().await;
            if !wanted() {
                return Ok(None);
            }
            let manager = Arc::clone(self);
            blocking(move || manager.recover_orphans()).await??;
            let plan = self.plan(stop())?;
            self.apply(plan, None).await?;
            let stopping: Vec<_> = gallery_ids
                .iter()
                .filter_map(|&gallery_id| self.stopping(gallery_id))
                .collect();
            if stopping.is_empty() {
                return Ok(Some(gate));
            }
            // Other commands run while the queens stop; one of them may start
            // these downloads again, so they are stopped once more.
            drop(gate);
            for stop in stopping {
                stopped(stop).await;
            }
        }
    }

    async fn run(self: &Arc<Self>, command: DownloadCommand) -> Result<(), Error> {
        let _gate = self.gate.lock().await;
        let manager = Arc::clone(self);
        blocking(move || manager.recover_orphans()).await??;
        let plan = self.plan(command)?;
        self.apply(plan, None).await
    }

    /// [`Manager::finish`] for a task that has no caller to tell: a failure is
    /// logged.
    pub(super) async fn end(
        self: &Arc<Self>,
        token: u64,
        finished: i32,
        downloaded: i32,
        total: i32,
        failed: bool,
    ) {
        if let Err(error) = self
            .finish(token, finished, downloaded, total, failed)
            .await
        {
            log::error!("download not finished: {error}");
        }
    }

    /// Ends the running download of run `token`; a callback of an earlier run
    /// is ignored.
    pub(super) async fn finish(
        self: &Arc<Self>,
        token: u64,
        finished: i32,
        downloaded: i32,
        total: i32,
        failed: bool,
    ) -> Result<(), Error> {
        let _gate = self.gate.lock().await;
        let Some(gallery_id) = self.expected(token) else {
            log::warn!("ignoring stale download callback");
            return Ok(());
        };
        let manager = Arc::clone(self);
        blocking(move || manager.recover_orphans()).await??;
        if let Some(item) = self.library.lists().get_mut(gallery_id) {
            item.gallery.pages = total;
        }
        let plan = self.plan(DownloadCommand::Finish { gallery_id, failed })?;
        self.apply(
            plan,
            Some(Completion {
                gallery_id,
                finished,
                downloaded,
                total,
                failed,
            }),
        )
        .await
    }

    /// The gallery of the running download when it is run `token`.
    pub(super) fn expected(&self, token: u64) -> Option<i64> {
        self.queue
            .locked()
            .current
            .as_ref()
            .filter(|current| current.token == token)
            .map(|current| current.gallery_id)
    }

    fn snapshot(&self) -> DownloadQueueSnapshot {
        let queue = self.queue.locked();
        DownloadQueueSnapshot {
            entries: self
                .library
                .lists()
                .items
                .iter()
                .map(|item| DownloadEntry {
                    gallery_id: item.gid(),
                    state: item.state,
                })
                .collect(),
            waiting: queue.waiting.iter().copied().collect(),
            current: queue.current.as_ref().map(|current| current.gallery_id),
        }
    }

    fn plan(&self, command: DownloadCommand) -> Result<DownloadQueuePlan, Error> {
        Ok(ehviewer_domain::download::reduce_download_queue(
            self.snapshot(),
            command,
        )?)
    }

    /// Resets the waiting and downloading states the queue does not hold, such
    /// as those of an imported backup.
    fn recover_orphans(&self) -> Result<(), Error> {
        let orphans: Vec<DownloadEntry> = {
            let queue = self.queue.locked();
            let current = queue.current.as_ref().map(|current| current.gallery_id);
            let waiting: HashSet<i64> = queue.waiting.iter().copied().collect();
            self.library
                .lists()
                .items
                .iter()
                .filter(|item| match item.state {
                    DownloadState::Waiting => !waiting.contains(&item.gid()),
                    DownloadState::Downloading => current != Some(item.gid()),
                    _ => false,
                })
                .map(|item| DownloadEntry {
                    gallery_id: item.gid(),
                    state: item.state,
                })
                .collect()
        };
        if orphans.is_empty() {
            return Ok(());
        }
        let changes = recover_download_queue(orphans)?.changes;
        let items: Vec<Arc<Item>> = {
            let mut lists = self.library.lists();
            changes
                .iter()
                .filter_map(|change| {
                    let item = lists.get_mut(change.gallery_id)?;
                    item.state = change.current;
                    Some(Arc::new(item.clone()))
                })
                .collect()
        };
        self.library.persist_states(&items)?;
        for item in items {
            self.library.emit(&Event::Changed(item));
        }
        Ok(())
    }
}
