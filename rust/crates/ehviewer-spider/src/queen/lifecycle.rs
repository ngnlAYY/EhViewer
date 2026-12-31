//! The ends of a queen's life: resolving the page count and stopping.

use std::io;
use std::sync::Arc;

use ehviewer_domain::file_rules::cbz_name;
use ehviewer_domain::reader::MAX_READER_PAGE_COUNT;
use ehviewer_domain::spider_info::SpiderInfo;

use super::{Fetching, Queen, blocking, cancel, job};
use crate::comic;
use crate::den::Den;
use crate::error::Error;
use crate::event::{Event, PageState};
use crate::info;
use crate::storage::BlobCache;
use ehviewer_locks::Locked;

/// Why the page count could not be resolved.
#[derive(Clone, Debug)]
pub(super) enum Unprepared {
    NoPages,
    Storage(io::ErrorKind, String),
}

impl Unprepared {
    pub(super) fn error(&self) -> Error {
        match self {
            Self::NoPages => Error::NoPages,
            Self::Storage(kind, message) => Error::Storage(io::Error::new(*kind, message.clone())),
        }
    }
}

impl Queen {
    pub(super) async fn prepare(&self) -> Result<usize, Unprepared> {
        let gallery = self.gallery();
        let den = Arc::clone(&self.den);
        let info_cache = Arc::clone(&self.services.info_cache);
        let summary = gallery.summary.clone();
        let local = blocking(move || -> io::Result<Option<SpiderInfo>> {
            den.find_directory(&summary)?;
            Ok(read_local(
                &den,
                info_cache.as_ref(),
                summary.gallery_id,
                &summary.token,
            ))
        })
        .await
        .and_then(|res| res)
        .map_err(|error| Unprepared::Storage(error.kind(), error.to_string()))?;
        let declared = gallery.summary.page_count;
        let loaded = match local {
            Some(info) if declared > 0 && declared != info.pages => {
                // The gallery's page count changed: refresh the preview page
                // size and tokens, keeping the old token map so the pages
                // that remain need no new token lookup.
                match self.info_from_previews().await {
                    Ok(fresh) => {
                        let pages = if fresh.pages > 0 {
                            fresh.pages
                        } else {
                            declared
                        };
                        let mut merged = fresh;
                        let mut tokens = info.p_token_map;
                        tokens.extend(merged.p_token_map);
                        merged.p_token_map = tokens;
                        merged.pages = pages;
                        Ok(merged)
                    }
                    Err(failure) => {
                        log::warn!("page tokens unavailable: {}", failure.message());
                        let mut fallback = info;
                        fallback.pages = declared;
                        Ok(fallback)
                    }
                }
            }
            Some(info) => Ok(info),
            None => self.info_from_previews().await,
        };
        let pages = match loaded {
            Ok(info) => {
                let pages = info.pages;
                *self.info.locked() = Some(info);
                pages
            }
            Err(failure) => {
                log::warn!("page tokens unavailable: {}", failure.message());
                gallery.summary.page_count
            }
        };
        let pages = usize::try_from(pages)
            .ok()
            .filter(|pages| (1..=MAX_READER_PAGE_COUNT).contains(pages))
            .ok_or(Unprepared::NoPages)?;
        self.gallery.locked().summary.page_count = i32::try_from(pages).unwrap_or(i32::MAX);
        self.core.locked().states = vec![PageState::None; pages];
        self.notify(&Event::Pages { pages });
        Ok(pages)
    }

    /// Ends the queen: no fetch starts any more, every running one is
    /// cancelled and waited for, a download gets its `ComicInfo.xml` and the
    /// metadata is stored. With `save_as_cbz` a download directory that holds
    /// its `<gid>.cbz` gets neither file, only the cached metadata: the gallery
    /// is kept as its archive.
    pub async fn stop(&self, save_as_cbz: bool) {
        self.finish_stop(save_as_cbz).await;
        self.ended.send_replace(true);
    }

    /// Returns once [`Queen::stop`] has ended, also for a caller that did not
    /// give back the last reference.
    pub async fn stopped(&self) {
        // The sender lives as long as `self`, so the wait cannot fail.
        let _ = self.ended.subscribe().wait_for(|ended| *ended).await;
    }

    async fn finish_stop(&self, save_as_cbz: bool) {
        self.core.locked().stopped = true;
        // Waits for a mode update that is making the download directory, so
        // that nothing makes it after the stop.
        let _serial = self.update_lock.lock().await;
        self.end_jobs().await;
        if save_as_cbz {
            let den = Arc::clone(&self.den);
            let gid = self.gallery().summary.gallery_id;
            let archived = blocking(move || archived(&den, gid)).await.unwrap_or(false);
            if archived {
                // The page tokens stay at hand: a newer version of the gallery
                // finds the pages of the archive by them.
                self.cache_info().await;
                return;
            }
        }
        let downloading = self.core.locked().fetching != Fetching::Requests;
        if downloading {
            let written = comic::write(
                &self.den,
                &self.services.engine,
                self.site(),
                &self.services.downloads,
                &self.gallery,
                true,
            )
            .await;
            if let Err(failure) = written {
                log::warn!("ComicInfo.xml not written: {}", failure.message());
            }
        }
        let info = { self.info.locked().clone() }.filter(|_| self.size() > 0);
        if let Some(info) = info {
            let den = Arc::clone(&self.den);
            let info_cache = Arc::clone(&self.services.info_cache);
            let written = blocking(move || write_info(&den, info_cache.as_ref(), &info)).await;
            match written {
                Ok(Ok(())) => {}
                Ok(Err(error)) | Err(error) => log::warn!("metadata not written: {error}"),
            }
        }
    }

    async fn cache_info(&self) {
        let info = { self.info.locked().clone() }.filter(|_| self.size() > 0);
        if let Some(info) = info {
            let info_cache = Arc::clone(&self.services.info_cache);
            let written = blocking(move || info::write_cache(info_cache.as_ref(), &info)).await;
            if let Err(error) = written {
                log::warn!("metadata not cached: {error}");
            }
        }
    }

    /// Cancels every job and returns once all of them have ended, so that
    /// none still writes a file of the gallery.
    async fn end_jobs(&self) {
        let ending: Vec<_> = self
            .core
            .locked()
            .jobs
            .values()
            .map(|job| {
                job.cancel(cancel::Reason::Dropped);
                job.finished()
            })
            .collect();
        for finished in ending {
            job::wait(finished).await;
        }
    }
}

fn read_local(den: &Den, info_cache: &dyn BlobCache, gid: i64, token: &str) -> Option<SpiderInfo> {
    info::read_stored(den.directory().as_deref(), info_cache, gid, token)
}

fn archived(den: &Den, gallery_id: i64) -> bool {
    den.directory()
        .is_some_and(|directory| directory.exists(&cbz_name(gallery_id)).unwrap_or(false))
}

fn write_info(den: &Den, info_cache: &dyn BlobCache, info: &SpiderInfo) -> io::Result<()> {
    // The cache first: it has the metadata also when the file cannot be written.
    info::write_cache(info_cache, info);
    if let Some(directory) = den.directory() {
        info::write_directory(directory.as_ref(), info)?;
    }
    Ok(())
}
