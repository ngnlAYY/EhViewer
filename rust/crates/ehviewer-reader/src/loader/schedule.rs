//! Requests, retries, restarts and the preload window.

use ehviewer_domain::reader::{
    ReaderScheduleAction, ReaderScheduleCommand, ReaderScheduleError, ReaderSchedulePlan,
    ReaderScheduleSnapshot, plan_reader_schedule,
};

use super::{Inner, PageLoader};
use crate::locks::Locked;
use crate::page::{Page, PageStatus};
use crate::picture::{Image, Pin};
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl Inner {
    fn snapshot(&self) -> ReaderScheduleSnapshot {
        ReaderScheduleSnapshot {
            page_states: self
                .pages
                .iter()
                .map(|page| page.status().schedule_state())
                .collect(),
            previous_index: u32::try_from(self.previous.load(Ordering::SeqCst)).ok(),
        }
    }
}

fn page_number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

impl PageLoader {
    /// Shows page `index` and preloads its neighbours in the direction of
    /// reading: a cached image, or the image a viewer still holds of the page,
    /// is used; anything else is fetched.
    ///
    /// # Errors
    /// [`ReaderScheduleError`] when `index` is outside the pages.
    pub fn request(&self, index: usize) -> Result<(), ReaderScheduleError> {
        let _schedule = self.inner.schedule.locked();
        if !self.inner.anchored.load(Ordering::SeqCst) {
            self.inner.anchor.store(index, Ordering::SeqCst);
        }
        let cached = self
            .inner
            .cache
            .locked()
            .get(index)
            .and_then(|image| image.pin());
        // An image the cache evicted lives on while a viewer holds it.
        let cached = cached.or_else(|| match self.inner.pages.get(index)?.status() {
            PageStatus::Ready(image) => image.pin(),
            _ => None,
        });
        let plan = plan_reader_schedule(
            &self.inner.snapshot(),
            ReaderScheduleCommand::Request {
                index: page_number(index),
                cached: cached.is_some(),
                prefetch_page_count: self.inner.prefetch_pages,
            },
        )?;
        self.apply(&plan, cached.as_ref());
        if let Some(pin) = cached {
            // The last user of an image the cache evicted meanwhile frees it
            // and sends the page showing it back to waiting.
            self.release_pin(index, pin);
        }
        Ok(())
    }

    /// Fetches page `index` again, dropping its cached image; `original` asks
    /// for the original image.
    ///
    /// # Errors
    /// [`ReaderScheduleError`] when `index` is outside the pages.
    pub fn retry_page(&self, index: usize, original: bool) -> Result<(), ReaderScheduleError> {
        let _schedule = self.inner.schedule.locked();
        let plan = plan_reader_schedule(
            &self.inner.snapshot(),
            ReaderScheduleCommand::Retry {
                index: page_number(index),
                original_image: original,
            },
        )?;
        self.apply(&plan, None);
        Ok(())
    }

    /// Sets whether the decoder crops a uniform border and decodes every page
    /// again with the new option.
    pub fn set_crop_border(&self, crop: bool) {
        self.inner.decoder.set_crop_border(crop);
        self.restart();
    }

    /// Releases every cached image and resets every page.
    pub fn restart(&self) {
        let _schedule = self.inner.schedule.locked();
        // A loader always has pages and a valid previous index, so planning succeeds.
        if let Ok(plan) =
            plan_reader_schedule(&self.inner.snapshot(), ReaderScheduleCommand::Restart)
        {
            self.apply(&plan, None);
        }
    }

    fn apply(&self, plan: &ReaderSchedulePlan, cached: Option<&Pin>) {
        let inner = &self.inner;
        for action in &plan.actions {
            match action {
                ReaderScheduleAction::SetPrevious { index } => {
                    inner.previous.store(i64::from(*index), Ordering::SeqCst);
                }
                ReaderScheduleAction::ResetOne { index } => inner.notify_wait(*index as usize),
                ReaderScheduleAction::UseCached { index } => {
                    let image: Arc<Image> = Arc::clone(
                        cached
                            .expect("a cached plan comes from a pinned image")
                            .image(),
                    );
                    inner.notify_succeed(*index as usize, &image, false);
                }
                ReaderScheduleAction::ResetAll => inner.pages.iter().for_each(Page::reset),
                ReaderScheduleAction::RemoveCache { index } => {
                    let removals = inner.cache.locked().remove(*index as usize);
                    inner.release(removals);
                }
                ReaderScheduleAction::ClearCache => {
                    let removals = inner.cache.locked().clear();
                    inner.release(removals);
                }
                ReaderScheduleAction::Fetch {
                    index,
                    force,
                    original_image,
                } => inner
                    .source
                    .fetch(self, *index as usize, *force, *original_image),
                ReaderScheduleAction::Prefetch {
                    pages,
                    bounds_start,
                    bounds_end,
                } => {
                    let last = i64::try_from(inner.pages.len() - 1).unwrap_or(i64::MAX);
                    let clamp =
                        |bound: i32| usize::try_from(i64::from(bound).clamp(0, last)).unwrap_or(0);
                    let pages: Vec<usize> = pages.iter().map(|page| *page as usize).collect();
                    inner.source.prefetch(
                        self,
                        &pages,
                        &(clamp(*bounds_start)..=clamp(*bounds_end)),
                    );
                }
            }
        }
    }
}
