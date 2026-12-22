//! Applying a reducer plan: cancelling and completing the running download,
//! persisting the state changes, reporting them and starting the next
//! download.

use std::sync::Arc;

use ehviewer_domain::download::progress::{
    DownloadProgressCommand, DownloadProgressSnapshot, plan_download_progress,
};
use ehviewer_domain::download::{DownloadQueueError, DownloadQueuePlan, DownloadState};
use ehviewer_spider::{Downloads, Gallery, Mode};
use tokio::sync::watch;

use super::commands::Completion;
use super::{Current, Held, Manager, blocking, stopped};
use crate::archive;
use crate::error::Error;
use crate::event::Event;
use crate::item::Item;
use ehviewer_locks::Locked;

/// What an existing archive means for a download that starts.
enum ArchiveStart {
    /// The archive holds every page; finish without a request.
    Archived,
    /// The archive lacks new pages; they were restored and the download runs
    /// to add the missing pages and archive them.
    Update,
    /// The archive could not be read or restored; fail the download.
    Failed,
    /// No archive exists; the download archives on completion when `save_as_cbz`.
    Download {
        /// Whether to archive when the download finishes.
        save_as_cbz: bool,
    },
}

impl Manager {
    /// Applies `plan` while the caller holds the gate.
    ///
    /// A failed database write does not stop the rest of the plan; the first
    /// failure is returned at the end.
    pub(super) async fn apply(
        self: &Arc<Self>,
        plan: DownloadQueuePlan,
        completion: Option<Completion>,
    ) -> Result<(), Error> {
        if let Some(gallery_id) = plan.cancel_gallery_id {
            self.detach(gallery_id, true)?;
        }
        let completed = match &completion {
            Some(result) => Some(self.complete(&plan, result)?),
            None => None,
        };
        {
            let mut queue = self.queue.locked();
            queue.waiting = plan.snapshot.waiting.iter().copied().collect();
            queue.starting = plan.start_gallery_id.is_some();
        }

        let mut changed = Vec::new();
        for change in &plan.changes {
            let item = {
                let mut lists = self.library.lists();
                let item = lists
                    .get_mut(change.gallery_id)
                    .ok_or(Error::InvalidInput)?;
                if change.current == DownloadState::Downloading {
                    let reset =
                        plan_download_progress(item.progress(), DownloadProgressCommand::Reset);
                    item.apply(&reset.snapshot);
                }
                item.state = change.current;
                Arc::new(item.clone())
            };
            changed.push(item);
        }
        let persisted = if changed.is_empty() {
            Ok(())
        } else {
            let library = Arc::clone(&self.library);
            let to_persist = changed.clone();
            blocking(move || library.persist_states(&to_persist)).await?
        };

        for item in changed
            .into_iter()
            .filter(|item| Some(item.gid()) != plan.start_gallery_id)
        {
            if Some(item.gid()) == plan.cancel_gallery_id {
                self.library.emit(&Event::Cancelled(Arc::clone(&item)));
            }
            if completed == Some(item.gid()) {
                self.library.emit(&Event::Finished(Arc::clone(&item)));
            }
            self.library.emit(&Event::Changed(item));
        }

        if let Some(gallery_id) = plan.start_gallery_id {
            self.start(gallery_id).await?;
        }
        persisted
    }

    /// Ends the running download with `result`: its counters and state are
    /// the finished ones and its worker is released. Returns its gallery.
    pub(super) fn complete(
        self: &Arc<Self>,
        plan: &DownloadQueuePlan,
        result: &Completion,
    ) -> Result<i64, Error> {
        let gallery_id = result.gallery_id;
        let progress = self
            .library
            .lists()
            .get(gallery_id)
            .map(Item::progress)
            .ok_or(Error::InvalidInput)?;
        let finished = plan_download_progress(
            progress,
            DownloadProgressCommand::Finish {
                finished: result.finished,
                downloaded: result.downloaded,
                total: result.total,
                failed: result.failed,
            },
        )
        .snapshot;
        let expected = plan
            .snapshot
            .entries
            .iter()
            .find(|entry| entry.gallery_id == gallery_id)
            .map(|entry| entry.state);
        if expected != Some(finished.state) {
            return Err(Error::InvalidInput);
        }
        self.detach(gallery_id, false)?;
        self.take_progress(gallery_id, &finished);
        Ok(gallery_id)
    }

    pub(super) fn take_progress(&self, gallery_id: i64, snapshot: &DownloadProgressSnapshot) {
        if let Some(item) = self.library.lists().get_mut(gallery_id) {
            item.apply(snapshot);
        }
    }

    /// Lets go of the running download `expected`: its worker stops (unless it
    /// is the caller) and its queen reference is released.
    pub(super) fn detach(self: &Arc<Self>, expected: i64, abort: bool) -> Result<(), Error> {
        let Current { task, held, .. } = {
            let mut queue = self.queue.locked();
            match queue.current.take() {
                Some(current) if current.gallery_id == expected => current,
                other => {
                    let running = other.as_ref().map(|current| current.gallery_id);
                    queue.current = other;
                    return Err(Error::Queue(DownloadQueueError::FinishNotCurrent {
                        gallery_id: expected,
                        current: running,
                    }));
                }
            }
        };
        if abort && let Some(task) = task {
            task.abort();
        }
        if let Some(held) = held {
            self.let_go(held);
        }
        Ok(())
    }

    /// Releases `held` in a task of its own: a stopping queen may fetch
    /// metadata before it writes, and no command waits for that under the gate.
    /// Whoever touches the directory next waits for the task.
    fn let_go(self: &Arc<Self>, held: Held) {
        let gallery_id = held.queen.gallery().summary.gallery_id;
        let (ended, stop) = watch::channel(());
        let manager = Arc::clone(self);
        tokio::spawn(async move {
            manager.release(held).await;
            drop(ended);
            // Tells the followers to look again at what still runs.
            if let Some(item) = manager.library.item(gallery_id) {
                manager.library.emit(&Event::Changed(Arc::new(item)));
            }
        });
        let mut queue = self.queue.locked();
        queue.stopping.retain(|_, stop| stop.has_changed().is_ok());
        queue.stopping.insert(gallery_id, stop);
    }

    /// Gives the queen reference back; when that stops the queen, an archived
    /// gallery loses its page files. A gallery whose archive holds another
    /// number of pages keeps them: its update did not finish, and they are in
    /// no archive.
    pub(super) async fn release(&self, held: Held) {
        match self
            .registry
            .release(&held.queen, Mode::Download, held.save_as_cbz)
            .await
        {
            Ok(true) => {
                let gallery = held.queen.gallery();
                let library = Arc::clone(&self.library);
                let save_as_cbz = held.save_as_cbz;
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
            Ok(false) => {}
            Err(error) => log::warn!("download reference not released: {error}"),
        }
    }

    /// Starts the download of `gallery_id`, which the plan made the running
    /// one. While the queen of its last run still stops, the run waits for it.
    fn start<'a>(
        self: &'a Arc<Self>,
        gallery_id: i64,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), Error>> + Send + 'a>> {
        Box::pin(async move {
            let item = Arc::new(self.library.item(gallery_id).ok_or(Error::InvalidInput)?);
            let token = {
                let mut queue = self.queue.locked();
                queue.tokens += 1;
                let token = queue.tokens;
                queue.starting = false;
                queue.current = Some(Current {
                    gallery_id,
                    token,
                    task: None,
                    held: None,
                });
                token
            };
            let Some(stop) = self.stopping(gallery_id) else {
                return self.begin(token, item).await;
            };
            self.settle(token, move |manager| async move {
                stopped(stop).await;
                let _gate = manager.gate.lock().await;
                let Some(item) = manager
                    .expected(token)
                    .and_then(|gallery_id| manager.library.item(gallery_id))
                else {
                    return;
                };
                if let Err(error) = manager.begin(token, Arc::new(item)).await {
                    log::error!("download not started: {error}");
                }
            });
            self.library.emit(&Event::Changed(item));
            Ok(())
        })
    }

    /// Runs the download of `item` as run `token`.
    async fn begin(self: &Arc<Self>, token: u64, item: Arc<Item>) -> Result<(), Error> {
        let gallery_id = item.gid();
        let library = Arc::clone(&self.library);
        let probe_item = Arc::clone(&item);
        let state = blocking(move || -> Result<ArchiveStart, Error> {
            let directory = library.directory_of(&probe_item).ok().flatten();
            let archived = match directory.as_deref() {
                Some(directory) => match archive::archived_pages(directory, gallery_id) {
                    Ok(Some(pages)) => Some((directory, pages)),
                    Ok(None) => None,
                    Err(error) => {
                        log::warn!("archive not read: {error}");
                        return Ok(ArchiveStart::Failed);
                    }
                },
                None => None,
            };
            if let Some((directory, stored)) = archived {
                let wanted = usize::try_from(probe_item.gallery.pages).unwrap_or_default();
                if stored == wanted {
                    return Ok(ArchiveStart::Archived);
                }
                return match archive::restore_archived_pages(directory, gallery_id, wanted) {
                    Ok(_) => Ok(ArchiveStart::Update),
                    Err(error) => {
                        log::warn!("archived pages not restored: {error}");
                        Ok(ArchiveStart::Failed)
                    }
                };
            }
            Ok(ArchiveStart::Download {
                save_as_cbz: library.settings()?.save_as_cbz,
            })
        })
        .await??;
        let save_as_cbz = match state {
            ArchiveStart::Archived => {
                self.library.emit(&Event::Changed(Arc::clone(&item)));
                let pages = item.gallery.pages;
                self.settle(token, move |manager| async move {
                    let _ = manager.finish(token, pages, pages, pages, false).await;
                });
                return Ok(());
            }
            ArchiveStart::Failed => {
                self.library.emit(&Event::Changed(Arc::clone(&item)));
                let total = item.gallery.pages.max(0);
                self.settle(token, move |manager| async move {
                    let _ = manager.finish(token, 0, 0, total, true).await;
                });
                return Ok(());
            }
            ArchiveStart::Update => true,
            ArchiveStart::Download { save_as_cbz } => save_as_cbz,
        };
        let gallery = Gallery {
            summary: item.summary(),
            tag_groups: None,
        };
        match self.registry.obtain(gallery, Mode::Download) {
            Ok(queen) => {
                let events = queen.subscribe();
                let worker = Arc::clone(self);
                let followed = Arc::clone(&queen);
                let task = tokio::spawn(async move {
                    worker
                        .work(token, gallery_id, followed, events, save_as_cbz)
                        .await;
                });
                self.attach_task(token, task, Some(Held { queen, save_as_cbz }));
            }
            Err(error) => {
                log::warn!("download not started: {error}");
                let total = item.gallery.pages.max(0);
                self.settle(token, move |manager| async move {
                    let _ = manager.finish(token, 0, 0, total, true).await;
                });
            }
        }
        self.library.emit(&Event::Started(Arc::clone(&item)));
        self.library.emit(&Event::Changed(item));
        Ok(())
    }

    /// Runs `work` as the task of run `token`.
    fn settle<F, Fut>(self: &Arc<Self>, token: u64, work: F)
    where
        F: FnOnce(Arc<Self>) -> Fut,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let task = tokio::spawn(work(Arc::clone(self)));
        self.attach_task(token, task, None);
    }

    pub(super) fn attach_task(
        &self,
        token: u64,
        task: tokio::task::JoinHandle<()>,
        held: Option<Held>,
    ) {
        if let Some(current) = self
            .queue
            .locked()
            .current
            .as_mut()
            .filter(|current| current.token == token)
        {
            current.task = Some(task);
            if held.is_some() {
                current.held = held;
            }
        }
    }
}
