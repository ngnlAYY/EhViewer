//! Page notifications and the decodes.

use std::fmt;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ehviewer_spider::PageError;

use super::{Inner, PageLoader};
use crate::decode;
use crate::memory::{Removal, retry_after_trim};
use crate::picture::{Content, Image, Pin};
use ehviewer_locks::Locked;

/// Why a page could not be loaded from its bytes.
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

    /// Starts the decodes the desk asks for while a decoder is free.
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

    /// Reads and decodes one page, trimming the cached images nobody holds
    /// or draws between attempts that ran out of memory. The loader's
    /// renderer keeps the pixels of a still page when it takes them.
    fn decode(&self, index: usize) -> Result<Arc<Image>, LoadError> {
        let content = self.read(index)?;
        Ok(match &self.renderer {
            Some(renderer) => Image::uploaded(content, renderer),
            None => Image::new(content),
        })
    }

    fn read(&self, index: usize) -> Result<Content, LoadError> {
        retry_after_trim(
            self.policy.decode_attempts,
            LoadError::is_out_of_memory,
            || {
                let mut desk = self.desk.locked();
                let removals = desk.forget_idle();
                self.release(removals);
            },
            || {
                let bytes = self.source.open(index).map_err(LoadError::Open)?;
                self.decoder.decode(bytes).map_err(LoadError::Decode)
            },
        )
    }

    /// Publishes the outcome of the decode of page `index` and starts the
    /// next decode. The page shows an image the cache keeps; an image the
    /// cache has no room for only leaves its size, and the image of a page
    /// asked for again since the decode started is dropped.
    fn finish(self: &Arc<Self>, index: usize, outcome: Result<Arc<Image>, LoadError>) {
        {
            let mut desk = self.desk.locked();
            if desk.finish(index) && !self.closed.load(Ordering::SeqCst) {
                let page = &self.pages[index];
                match outcome {
                    Ok(image) => {
                        let size = self.policy.entry_size(image.allocation_size());
                        let (kept, removals) = desk.store(index, Arc::clone(&image), size);
                        self.release(removals);
                        if kept {
                            page.ready(image);
                        } else {
                            page.measured(&image);
                        }
                    }
                    Err(error) => page.failed(Some(PageError::plain(error.to_string()))),
                }
            }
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
            self.inner.dispatch();
        }
    }

    /// Reports the download progress of page `index`, from zero to one.
    pub fn notify_percent(&self, index: usize, fraction: f32) {
        if let Some(page) = self.inner.pages.get(index) {
            page.progress(fraction);
        }
    }

    /// Reports page `index` failed with `error`.
    pub fn notify_failed(&self, index: usize, error: Option<PageError>) {
        if let Some(page) = self.inner.pages.get(index) {
            page.failed(error);
        }
    }

    /// Gives back a user of page `index`'s image; a page whose image nobody
    /// else uses goes back to waiting, and is decoded again when the reader
    /// needs it.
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
        self.inner.dispatch();
    }
}
