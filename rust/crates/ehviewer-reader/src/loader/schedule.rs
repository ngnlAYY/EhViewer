//! Requests, retries, restarts and the preload window.

use ehviewer_domain::reader::{
    ReaderScheduleAction, ReaderScheduleCommand, ReaderScheduleError, ReaderSchedulePlan,
    ReaderScheduleSnapshot, plan_reader_schedule,
};
use ehviewer_image::picture::{Image, Pin};
use ehviewer_locks::Locked;

use super::{Inner, PageLoader};
use crate::page::{Page, PageStatus};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

impl Inner {
    fn plan(
        &self,
        command: ReaderScheduleCommand,
    ) -> Result<ReaderSchedulePlan, ReaderScheduleError> {
        let snapshot = ReaderScheduleSnapshot {
            page_count: self.pages.len(),
            previous_index: u32::try_from(self.previous.load(Ordering::SeqCst)).ok(),
        };
        plan_reader_schedule(&snapshot, command, |index| {
            self.pages[index].schedule_state()
        })
    }

    /// Counts the time from now until page `index` has its image, unless a
    /// decode that just ended has given it one.
    fn count_wait(&self, index: usize) {
        let desk = self.desk.locked();
        if desk.answers(index) {
            return;
        }
        let now = Instant::now();
        let stored = !desk.refetches(index) && self.source.stored(index);
        let mut waits = self.waits.locked();
        waits.ask(index, now);
        if desk.shows(index) {
            waits.show(index, now);
        }
        if stored {
            waits.store(index, now);
        }
        if desk.decodes(index) {
            waits.join(index, now);
        }
    }
}

fn page_number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

impl PageLoader {
    /// Shows page `index` and preloads its neighbours in the direction of
    /// reading: a cached image, or the image a viewer still holds of the page,
    /// is used; anything else is fetched. The page is held for its viewer
    /// until [`PageLoader::cancel_request`]: it is decoded before the pages
    /// nobody holds and its image stays cached.
    ///
    /// # Errors
    /// [`ReaderScheduleError`] when `index` is outside the pages.
    pub fn request(&self, index: usize) -> Result<(), ReaderScheduleError> {
        let _schedule = self.inner.schedule.locked();
        // Until the viewer says which page it shows, the requested one is it.
        let shows = index < self.size() && !self.inner.anchored.load(Ordering::SeqCst);
        let cached = {
            let mut desk = self.inner.desk.locked();
            if index < self.size() {
                desk.hold(index);
            }
            if shows {
                desk.show(index);
            }
            desk.cached(index).and_then(|image| image.pin())
        };
        if shows {
            self.inner.waits.locked().show(index, Instant::now());
            self.inner.source.show(index);
        }
        // An image the cache evicted lives on while a viewer holds it.
        let cached = cached.or_else(|| match self.inner.pages.get(index)?.status() {
            PageStatus::Ready(image) => image.pin(),
            _ => None,
        });
        let plan = self.inner.plan(ReaderScheduleCommand::Request {
            index: page_number(index),
            cached: cached.is_some(),
            prefetch_page_count: self.inner.prefetch_pages,
        })?;
        if cached.is_none() {
            self.inner.count_wait(index);
        }
        self.apply(&plan, cached.as_ref());
        if let Some(pin) = cached {
            self.release_pin(index, pin);
        }
        self.inner.dispatch();
        Ok(())
    }

    /// Fetches page `index` again, dropping its cached image; `original` asks
    /// for the original image.
    ///
    /// # Errors
    /// [`ReaderScheduleError`] when `index` is outside the pages.
    pub fn retry_page(&self, index: usize, original: bool) -> Result<(), ReaderScheduleError> {
        let _schedule = self.inner.schedule.locked();
        let plan = self.inner.plan(ReaderScheduleCommand::Retry {
            index: page_number(index),
            original_image: original,
        })?;
        self.inner.desk.locked().refetch(index);
        self.inner.waits.locked().forget(index);
        self.inner.count_wait(index);
        self.apply(&plan, None);
        self.inner.desk.locked().resume();
        self.inner.dispatch();
        Ok(())
    }

    /// Sets whether the decoder crops a uniform border and decodes every page
    /// again with the new option.
    pub fn set_crop_border(&self, crop: bool) {
        self.inner.decoder.set_crop_border(crop);
        self.restart();
    }

    /// Releases every cached image and resets every page; the pages the
    /// reader needs are decoded again.
    pub fn restart(&self) {
        let _schedule = self.inner.schedule.locked();
        // A loader always has pages and a valid previous index, so planning succeeds.
        if let Ok(plan) = self.inner.plan(ReaderScheduleCommand::Restart) {
            self.inner.desk.locked().outdate_all();
            self.apply(&plan, None);
            self.inner.dispatch();
        }
    }

    fn apply(&self, plan: &ReaderSchedulePlan, cached: Option<&Pin>) {
        let inner = &self.inner;
        for action in &plan.actions {
            match action {
                ReaderScheduleAction::SetPrevious { index } => {
                    inner.previous.store(i64::from(*index), Ordering::SeqCst);
                }
                ReaderScheduleAction::ResetOne { index } => {
                    // A decode that ended since the plan was made has answered it:
                    // the page keeps that image and is not decoded again.
                    let desk = inner.desk.locked();
                    if !desk.answers(*index as usize) {
                        inner.pages[*index as usize].reset();
                    }
                }
                ReaderScheduleAction::UseCached { index } => {
                    let image: Arc<Image> = Arc::clone(
                        cached
                            .expect("a cached plan comes from a pinned image")
                            .image(),
                    );
                    if !inner.closed.load(Ordering::SeqCst) {
                        inner.pages[*index as usize].ready(image);
                    }
                }
                ReaderScheduleAction::ResetAll => inner.pages.iter().for_each(Page::reset),
                ReaderScheduleAction::RemoveCache { index } => {
                    let mut desk = inner.desk.locked();
                    let removals = desk.forget(*index as usize);
                    inner.release(removals);
                }
                ReaderScheduleAction::ClearCache => {
                    let mut desk = inner.desk.locked();
                    let removals = desk.forget_all();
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
