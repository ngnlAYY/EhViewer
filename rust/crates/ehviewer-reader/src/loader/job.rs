//! Page notifications and the decode jobs.

use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ehviewer_spider::PageError;

use super::{Inner, Job, PageLoader};
use crate::decode;
use crate::locks::Locked;
use crate::memory::{Removal, retry_after_trim};
use crate::page::PageStatus;
use crate::picture::{Image, Pin};

/// Why a page could not be loaded from its bytes.
#[derive(Debug)]
enum LoadError {
    Open(io::Error),
    Decode(decode::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => error.fmt(f),
            Self::Decode(error) => error.fmt(f),
        }
    }
}

impl LoadError {
    fn is_out_of_memory(&self) -> bool {
        matches!(self, Self::Decode(error) if error.is_out_of_memory())
    }
}

impl Inner {
    pub(super) fn notify_wait(&self, index: usize) {
        self.pages[index].reset();
    }

    pub(super) fn notify_succeed(&self, index: usize, image: &Arc<Image>, replace_cache: bool) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        if replace_cache {
            let size = self.policy.entry_size(image.allocation_size());
            let anchor = self.anchor.load(Ordering::SeqCst).min(self.pages.len() - 1);
            let removals = {
                let mut cache = self.cache.locked();
                if self.closed.load(Ordering::SeqCst) {
                    return;
                }
                cache.put_near(anchor, index, Arc::clone(image), size)
            };
            self.release(removals);
        }
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        self.pages[index].ready(Arc::clone(image));
        // Another decode may have evicted the image between its put and the
        // page showing it; that eviction found the page not showing it yet.
        if image.users() == 0 {
            self.pages[index].reset_if_showing(image);
        }
    }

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

    fn index_lock(&self, index: usize) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(self.index_locks.locked().entry(index).or_default())
    }

    /// Forgets the job `id` of page `index`, so that the page can start a new
    /// one as soon as its outcome is published.
    fn finish_job(&self, index: usize, id: u64) {
        let mut jobs = self.jobs.locked();
        if jobs.get(&index).is_some_and(|job| job.id == id) {
            jobs.remove(&index);
        }
    }

    /// Reads, decodes and publishes one page, trimming idle cache entries
    /// between attempts that ran out of memory.
    fn decode_page(&self, index: usize, id: u64) -> Result<(), LoadError> {
        let decoded = retry_after_trim(
            self.policy.decode_attempts,
            LoadError::is_out_of_memory,
            || {
                let removals = self.cache.locked().remove_if(|image| image.users() == 1);
                self.release(removals);
            },
            || {
                let bytes = self.source.open(index).map_err(LoadError::Open)?;
                self.decoder.decode(bytes).map_err(LoadError::Decode)
            },
        );
        self.finish_job(index, id);
        self.notify_succeed(index, &Image::new(decoded?), true);
        Ok(())
    }
}

async fn decode_job(inner: Arc<Inner>, index: usize, id: u64) {
    let page = inner.index_lock(index).lock_owned().await;
    let permit = Arc::clone(&inner.permits)
        .acquire_owned()
        .await
        .expect("the decode semaphore is never closed");
    let worker = Arc::clone(&inner);
    // The blocking task publishes the page itself, so a cancelled job still
    // finishes the decode it started.
    let outcome = tokio::task::spawn_blocking(move || {
        let _held = (page, permit);
        worker.decode_page(index, id)
    })
    .await;
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => inner.pages[index].failed(Some(PageError::plain(error.to_string()))),
        Err(_) => {
            inner.finish_job(index, id);
            inner.pages[index].failed(Some(PageError::plain(
                "the decoder stopped unexpectedly".to_owned(),
            )));
        }
    }
}

impl PageLoader {
    /// Reports the bytes of page `index` available: a decode job starts
    /// unless one is running for the page.
    pub fn notify_source_ready(&self, index: usize) {
        if index >= self.size() {
            return;
        }
        if matches!(self.inner.pages[index].status(), PageStatus::Ready(_)) {
            return;
        }
        let mut jobs = self.inner.jobs.locked();
        if jobs.contains_key(&index) {
            return;
        }
        let id = self.inner.next_job.fetch_add(1, Ordering::SeqCst);
        let handle = self
            .inner
            .handle
            .spawn(decode_job(Arc::clone(&self.inner), index, id));
        jobs.insert(index, Job { id, handle });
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
    /// else uses goes back to waiting.
    pub fn release_pin(&self, index: usize, pin: Pin) {
        let image = Arc::clone(pin.image());
        if !pin.release() {
            return;
        }
        if let Some(page) = self.inner.pages.get(index) {
            page.reset_if_showing(&image);
        }
    }

    /// Sends page `index` back to waiting when it still shows `image` after
    /// the image lost its last user, so a viewer that cannot pin it asks for
    /// the page again.
    pub fn reset_released(&self, index: usize, image: &Arc<Image>) {
        if image.users() == 0
            && let Some(page) = self.inner.pages.get(index)
        {
            page.reset_if_showing(image);
        }
    }

    /// Cancels the decode job of page `index`, which then fails without a
    /// message. A job that already finished is left alone.
    pub fn cancel_request(&self, index: usize) {
        let job = self.inner.jobs.locked().remove(&index);
        if let Some(job) = job {
            job.handle.abort();
            self.notify_failed(index, None);
        }
    }
}
