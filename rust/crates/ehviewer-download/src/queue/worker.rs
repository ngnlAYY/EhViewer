//! The task that follows the queen of the running download.

use std::sync::Arc;

use ehviewer_domain::download::progress::{DownloadProgressCommand, plan_download_progress};
use ehviewer_spider::{Downloads, Event as Spider, Queen};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{MissedTickBehavior, interval};

use super::Manager;
use super::speed::Speed;
use crate::archive::{self, Context};
use crate::event::Event;

impl Manager {
    /// Follows `queen` until its gallery is complete, then finishes the task
    /// of run `token`.
    pub(super) async fn work(
        self: Arc<Self>,
        token: u64,
        gallery_id: i64,
        queen: Arc<Queen>,
        mut events: UnboundedReceiver<Spider>,
        save_as_cbz: bool,
    ) {
        let mut speed = Speed::new(self.pacing.speed_window);
        let mut ticker = interval(self.pacing.speed_sample);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        ticker.tick().await;
        match queen.await_ready().await {
            Ok(pages) => self.report(token, Progress::Pages(pages)).await,
            Err(error) => {
                log::warn!("download of {gallery_id} cannot start: {error}");
                let total = queen.gallery().summary.page_count.max(0);
                self.end(token, 0, 0, total, true).await;
                return;
            }
        }
        loop {
            tokio::select! {
                event = events.recv() => {
                    let Some(event) = event else { return };
                    if self.follow(token, &queen, &mut speed, event, save_as_cbz).await {
                        return;
                    }
                }
                _ = ticker.tick() => {
                    if let Some(bytes_per_second) = speed.sample() {
                        let transfers = speed.transfers();
                        self.report(token, Progress::Speed { bytes_per_second, transfers }).await;
                    }
                }
            }
        }
    }

    /// Handles one event of the queen; true when the download is over.
    async fn follow(
        self: &Arc<Self>,
        token: u64,
        queen: &Arc<Queen>,
        speed: &mut Speed,
        event: Spider,
        save_as_cbz: bool,
    ) -> bool {
        match event {
            Spider::Pages { pages } => self.report(token, Progress::Pages(pages)).await,
            Spider::Fatal(fatal) => {
                self.library.emit(&Event::Fatal(fatal));
                let manager = Arc::clone(self);
                tokio::spawn(async move {
                    if let Err(error) = manager.stop_all().await {
                        log::error!("downloads not stopped: {error}");
                    }
                });
            }
            Spider::Download {
                index,
                content_length,
                received,
                bytes_read,
            } => speed.on_download(index, content_length, received, bytes_read),
            Spider::PageSuccess {
                index,
                finished,
                downloaded,
                total,
            } => {
                speed.on_done(index);
                self.report(
                    token,
                    Progress::Page {
                        finished,
                        downloaded,
                        total,
                        stored: true,
                    },
                )
                .await;
            }
            Spider::PageFailure {
                index,
                finished,
                downloaded,
                total,
                ..
            } => {
                speed.on_done(index);
                self.report(
                    token,
                    Progress::Page {
                        finished,
                        downloaded,
                        total,
                        stored: false,
                    },
                )
                .await;
            }
            Spider::Finished {
                finished,
                downloaded,
                total,
                failed,
            } => {
                speed.finish();
                if !failed {
                    self.prune(queen, total).await;
                }
                // A page fetched again meanwhile can be replaced under the
                // first attempt, so a failed archive is tried once more.
                let failed = failed
                    || (save_as_cbz
                        && !self.archive(token, queen, total).await
                        && !self.archive(token, queen, total).await);
                let count = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
                self.end(
                    token,
                    count(finished),
                    count(downloaded),
                    count(total),
                    failed,
                )
                .await;
                return true;
            }
            Spider::PageReady { .. } => {}
        }
        false
    }

    /// Deletes page files the finished gallery no longer has; failures are
    /// logged.
    async fn prune(&self, queen: &Arc<Queen>, pages: usize) {
        let summary = queen.gallery().summary;
        let library = Arc::clone(&self.library);
        let pruned = super::blocking(move || -> std::io::Result<()> {
            let directory = Downloads::directory(library.as_ref(), &summary, false)?;
            match directory {
                Some(directory) => archive::prune_pages(directory.as_ref(), pages),
                None => Ok(()),
            }
        })
        .await;
        match pruned {
            Ok(Ok(())) => {}
            Ok(Err(error)) | Err(crate::error::Error::Io(error)) => {
                log::warn!("obsolete pages not removed: {error}");
            }
            Err(error) => log::warn!("obsolete pages not removed: {error}"),
        }
    }

    /// Archives the finished gallery; false when that failed.
    async fn archive(&self, token: u64, queen: &Arc<Queen>, pages: usize) -> bool {
        let mut gallery = queen.gallery();
        let context = Context {
            engine: &self.engine,
            site: (self.site)(),
            downloads: self.library.as_ref(),
        };
        let library = Arc::clone(&self.library);
        let summary = gallery.summary.clone();
        let archived = async {
            let directory = match super::blocking(move || {
                Downloads::directory(library.as_ref(), &summary, false)
            })
            .await
            {
                Ok(dir) => dir
                    .map_err(archive::Error::Io)?
                    .ok_or(archive::Error::Io(std::io::ErrorKind::NotFound.into()))?,
                Err(crate::error::Error::Io(io_error)) => return Err(archive::Error::Io(io_error)),
                Err(other) => return Err(archive::Error::Io(std::io::Error::other(other))),
            };
            // A run that was let go of writes no archive.
            let writing = self.writing(token).ok_or(archive::Error::Interrupted)?;
            let (artists, made) =
                archive::make(context, directory, &mut gallery, pages, writing).await;
            if let Some(artists) = artists {
                // The report writes the database.
                let library = Arc::clone(&self.library);
                let gallery_id = gallery.summary.gallery_id;
                if let Err(error) =
                    super::blocking(move || library.artists_written(gallery_id, &artists)).await
                {
                    log::warn!("artists not stored: {error}");
                }
            }
            made
        }
        .await;
        if let Err(error) = &archived {
            log::warn!("gallery not archived: {error}");
        }
        archived.is_ok()
    }

    async fn report(self: &Arc<Self>, token: u64, progress: Progress) {
        let _gate = self.gate.lock().await;
        let Some(gallery_id) = self.expected(token) else {
            log::warn!("ignoring stale download callback");
            return;
        };
        let (command, listener) = match progress {
            Progress::Pages(pages) => {
                self.set_pages(gallery_id, pages);
                (
                    DownloadProgressCommand::SetPages {
                        total: count(pages),
                    },
                    false,
                )
            }
            Progress::Page {
                finished,
                downloaded,
                total,
                stored,
            } => (
                DownloadProgressCommand::SetPageResult {
                    finished: count(finished),
                    downloaded: count(downloaded),
                    total: count(total),
                },
                stored,
            ),
            Progress::Speed {
                bytes_per_second,
                transfers,
            } => (
                DownloadProgressCommand::Estimate {
                    speed_bytes_per_second: bytes_per_second,
                    transfers,
                },
                true,
            ),
        };
        let item = {
            let mut lists = self.library.lists();
            let Some(item) = lists.get_mut(gallery_id) else {
                return;
            };
            item.apply(&plan_download_progress(item.progress(), command).snapshot);
            Arc::new(item.clone())
        };
        if listener {
            self.library.emit(&Event::Progress(Arc::clone(&item)));
        }
        self.library.emit(&Event::Changed(item));
    }

    fn set_pages(&self, gallery_id: i64, pages: usize) {
        if let Some(item) = self.library.lists().get_mut(gallery_id) {
            item.gallery.pages = count(pages);
        }
    }
}

#[cfg(test)]
mod tests;

fn count(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

enum Progress {
    Pages(usize),
    Page {
        finished: usize,
        downloaded: usize,
        total: usize,
        stored: bool,
    },
    Speed {
        bytes_per_second: i64,
        transfers: Vec<ehviewer_domain::download::progress::ActiveDownloadTransfer>,
    },
}
