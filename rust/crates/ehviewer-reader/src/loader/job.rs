//! Page notifications and the decodes.

use std::fmt;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ehviewer_image::decode::{self, Rendition};
use ehviewer_image::picture::{Content, Image, Pin};
use ehviewer_locks::Locked;
use ehviewer_spider::PageError;

use super::timing::{Decoded, Effort, End};
use super::{Inner, PageLoader};
use crate::memory::{Removal, retry_after_trim};

#[derive(Debug)]
enum LoadError {
    Open(io::Error),
    Decode(decode::Error),
    Panic,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => error.fmt(f),
            Self::Decode(error) => error.fmt(f),
            Self::Panic => f.write_str("the decoder stopped unexpectedly"),
        }
    }
}

impl LoadError {
    fn is_out_of_memory(&self) -> bool {
        matches!(self, Self::Decode(error) if error.is_out_of_memory())
    }
}

impl Inner {
    /// Gives the cache's count of each removed image back; a page that shows
    /// an image nobody else uses goes back to waiting.
    pub(super) fn release(&self, removals: Vec<Removal>) {
        for removal in removals {
            match removal {
                Removal::Gone { index, image } => {
                    if image.unpin() {
                        self.pages[index].reset_if_showing(&image);
                    }
                }
                Removal::Replaced { image } => {
                    image.unpin();
                }
            }
        }
    }

    pub(super) fn dispatch(self: &Arc<Self>) {
        loop {
            let index = {
                let mut desk = self.desk.locked();
                if self.closed.load(Ordering::SeqCst) {
                    return;
                }
                let Some((index, size)) =
                    desk.next(&self.pages, self.source.as_ref(), &self.policy)
                else {
                    return;
                };
                desk.start(index, size);
                self.waits.locked().decode(index, Instant::now());
                index
            };
            let inner = Arc::clone(self);
            drop(self.handle.spawn_blocking(move || {
                let outcome = catch_unwind(AssertUnwindSafe(|| inner.decode(index)))
                    .unwrap_or(Err(LoadError::Panic));
                inner.finish(index, outcome);
            }));
        }
    }

    fn decode(&self, index: usize) -> Result<Arc<Image>, LoadError> {
        let (content, effort) = self.read(index)?;
        self.desk.locked().measured(content.source);
        let mut decoded = Decoded::new(index, &content, effort);
        let begun = Instant::now();
        let image = match &self.renderer {
            Some(renderer) => Image::uploaded(content, renderer),
            None => Image::new(content),
        };
        decoded.effort.uploading = begun.elapsed();
        log::info!("{decoded}");
        Ok(image)
    }

    /// Trims the cached images nobody holds or draws between attempts that
    /// run out of memory.
    fn read(&self, index: usize) -> Result<(Content, Effort), LoadError> {
        retry_after_trim(
            self.policy.decode_attempts,
            LoadError::is_out_of_memory,
            || {
                let mut desk = self.desk.locked();
                let removals = desk.forget_idle();
                self.release(removals);
            },
            || {
                let begun = Instant::now();
                let file = self.source.open(index).map_err(LoadError::Open)?;
                let (bytes, reading) = (file.len(), begun.elapsed());
                let content = self
                    .decoder
                    .decode(file, Rendition::Reading)
                    .map_err(LoadError::Decode)?;
                let effort = Effort {
                    bytes,
                    reading,
                    decoding: begun.elapsed().saturating_sub(reading),
                    uploading: Duration::ZERO,
                };
                Ok((content, effort))
            },
        )
    }

    fn end_wait(&self, index: usize, end: End) {
        let waited = self.waits.locked().end(index, end, Instant::now());
        if let Some(waited) = waited {
            log::info!("{waited}");
        }
    }

    /// Publishes the outcome of the decode of page `index` and starts the
    /// next decode. The page shows an image the cache keeps; an image the
    /// cache has no room for only leaves its size, and the image of a page
    /// asked for again since the decode started is dropped.
    fn finish(self: &Arc<Self>, index: usize, outcome: Result<Arc<Image>, LoadError>) {
        let mut waited = None;
        match &outcome {
            Ok(_) => {}
            // The text of the source may name files of the reader's archive.
            Err(LoadError::Open(error)) => log::warn!("page {index} not read: {}", error.kind()),
            Err(error) => log::warn!("page {index} not decoded: {error}"),
        }
        {
            let mut desk = self.desk.locked();
            if matches!(&outcome, Err(error) if error.is_out_of_memory()) {
                desk.ran_out_of_memory();
            }
            if desk.finish(index) && !self.closed.load(Ordering::SeqCst) {
                let page = &self.pages[index];
                match outcome {
                    Ok(image) => {
                        let size = self.policy.entry_size(image.allocation_size());
                        let (kept, removals) = desk.store(index, Arc::clone(&image), size);
                        self.release(removals);
                        if kept {
                            page.ready(image);
                            waited = self.waits.locked().end(index, End::Image, Instant::now());
                        } else {
                            page.measured(&image);
                        }
                    }
                    Err(error) => {
                        page.failed(Some(PageError::plain(error.to_string())));
                        waited = self.waits.locked().end(index, End::Failure, Instant::now());
                    }
                }
            }
        }
        if let Some(waited) = waited {
            log::info!("{waited}");
        }
        self.dispatch();
    }
}

impl PageLoader {
    /// Reports the bytes of page `index` stored: a failed page waits again,
    /// and the page is decoded when the reader needs it.
    pub fn notify_source_ready(&self, index: usize) {
        if let Some(page) = self.inner.pages.get(index) {
            page.reset_if_failed();
            self.inner.waits.locked().store(index, Instant::now());
            self.inner.dispatch();
        }
    }

    /// Reports the download progress of page `index`, from zero to one.
    pub fn notify_percent(&self, index: usize, fraction: f32) {
        if let Some(page) = self.inner.pages.get(index) {
            page.progress(fraction);
        }
    }

    /// Reports that bytes of page `index` arrive.
    pub(crate) fn notify_arrival(&self, index: usize) {
        self.inner.waits.locked().arrive(index, Instant::now());
    }

    /// Reports page `index` failed with `error`.
    pub fn notify_failed(&self, index: usize, error: Option<PageError>) {
        if let Some(page) = self.inner.pages.get(index) {
            page.failed(error);
            self.inner.end_wait(index, End::Failure);
        }
    }

    /// Gives back a user of page `index`'s image, then does
    /// [`PageLoader::reset_released`] when it was the last.
    pub fn release_pin(&self, index: usize, pin: Pin) {
        let image = Arc::clone(pin.image());
        if pin.release() {
            self.reset_released(index, &image);
        }
    }

    /// Sends page `index` back to waiting when it still shows `image` after
    /// the image lost its last user; the page is decoded again when the
    /// reader needs it.
    pub fn reset_released(&self, index: usize, image: &Arc<Image>) {
        if image.users() == 0
            && let Some(page) = self.inner.pages.get(index)
            && page.reset_if_showing(image)
        {
            self.inner.dispatch();
        }
    }

    /// Ends the request of page `index`: no viewer holds the page any more,
    /// so it is decoded only while the reader is near it and its image
    /// leaves the cache when the room is needed. A decode that runs
    /// finishes.
    pub fn cancel_request(&self, index: usize) {
        {
            let mut desk = self.inner.desk.locked();
            let removals = desk.let_go(index);
            self.inner.release(removals);
        }
        self.inner.end_wait(index, End::Left);
        self.inner.dispatch();
    }
}
