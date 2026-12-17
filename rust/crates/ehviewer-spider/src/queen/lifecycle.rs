//! The ends of a queen's life: resolving the page count and stopping.

use std::io;

use ehviewer_domain::reader::MAX_READER_PAGE_COUNT;
use ehviewer_domain::spider_info::SpiderInfo;

use super::{Queen, Unprepared, cancel};
use crate::comic;
use crate::event::{Event, PageState};
use crate::gallery::Gallery;
use crate::info;
use crate::locks::Locked;

impl Queen {
    pub(super) async fn prepare(&self) -> Result<usize, Unprepared> {
        let gallery = self.gallery();
        self.den
            .find_directory(&gallery.summary)
            .map_err(|error| Unprepared::Storage(error.kind(), error.to_string()))?;
        let loaded = match self.read_local(&gallery) {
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

    /// The metadata file of the download directory, else the cache.
    fn read_local(&self, gallery: &Gallery) -> Option<SpiderInfo> {
        let (gid, token) = (gallery.summary.gallery_id, gallery.summary.token.as_str());
        self.den
            .directory()
            .and_then(|directory| info::read_directory(directory.as_ref(), gid, token))
            .or_else(|| info::read_cache(self.services.info_cache.as_ref(), gid, token))
    }

    /// Ends the queen: a download gets its `ComicInfo.xml`, the metadata is
    /// stored and every fetch is cancelled. With `save_as_cbz` a download
    /// directory that holds its `<gid>.cbz` gets neither, because the files
    /// are about to be removed.
    pub async fn stop(&self, save_as_cbz: bool) {
        if save_as_cbz && self.archived() {
            self.cancel_jobs();
            return;
        }
        let downloading = self.core.locked().worker_download_mode;
        if downloading {
            let written = comic::write(
                &self.den,
                &self.services.engine,
                self.site(),
                self.services.downloads.as_ref(),
                &self.gallery,
                true,
            )
            .await;
            if let Err(failure) = written {
                log::warn!("ComicInfo.xml not written: {}", failure.message());
            }
        }
        if let Err(error) = self.write_info() {
            log::warn!("metadata not written: {error}");
        }
        self.cancel_jobs();
    }

    /// Whether the download directory holds the archive of the gallery.
    fn archived(&self) -> bool {
        let gallery_id = self.gallery().summary.gallery_id;
        self.den.directory().is_some_and(|directory| {
            directory
                .exists(&format!("{gallery_id}.cbz"))
                .unwrap_or(false)
        })
    }

    fn cancel_jobs(&self) {
        for job in self.core.locked().jobs.values() {
            job.cancel(cancel::Reason::Dropped);
        }
    }

    /// Stores the metadata in the download directory and the cache.
    fn write_info(&self) -> io::Result<()> {
        let Some(info) = self.info.locked().clone() else {
            return Ok(());
        };
        if self.size() == 0 {
            return Ok(());
        }
        if let Some(directory) = self.den.directory() {
            info::write_directory(directory.as_ref(), &info)?;
        }
        info::write_cache(self.services.info_cache.as_ref(), &info);
        Ok(())
    }
}
