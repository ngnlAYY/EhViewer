//! Page jobs: one task per page, on a bounded number of workers.

use std::ops::RangeInclusive;
use std::sync::Arc;

use tokio::sync::watch;

use super::cancel::{Cancel, Reason};
use super::{Core, Fetching, Queen, fetch};
use crate::error::{Error, PageError};
use crate::event::{Event, PageState};
use ehviewer_locks::Locked;

#[derive(Clone, Copy, Debug)]
pub(super) struct Request {
    pub(super) force: bool,
    pub(super) original: bool,
    /// Whether a running attempt was replaced, so the first attempt only
    /// collects the key that skips the failing server.
    pub(super) skip_hath: bool,
}

pub(super) struct Job {
    cancel: Cancel,
    finished: watch::Receiver<bool>,
}

impl Job {
    fn is_active(&self) -> bool {
        self.cancel.reason().is_none() && !*self.finished.borrow()
    }

    pub(super) fn cancel(&self, reason: Reason) {
        self.cancel.cancel(reason);
    }

    pub(super) fn finished(&self) -> watch::Receiver<bool> {
        self.finished.clone()
    }
}

pub(super) async fn wait(mut finished: watch::Receiver<bool>) {
    // A dropped sender also means the job is over.
    let _ = finished.wait_for(|done| *done).await;
}

/// Marks the job finished when its task ends, however it ends.
struct Finish(watch::Sender<bool>);

impl Drop for Finish {
    fn drop(&mut self) {
        self.0.send_replace(true);
    }
}

impl Queen {
    /// Requests page `index`. A stored page is announced as ready; otherwise
    /// the page is fetched and announced when it is stored. A failed page is
    /// fetched again. `force` fetches a stored or failed page again, replacing
    /// a running fetch; `original` asks for the original image. In download
    /// mode every page has its job: only a failed page, or a stored one asked
    /// for with `force`, gets a new one, and any other request waits for the
    /// page's job.
    ///
    /// # Errors
    /// [`Error::NotReady`] before the page count is resolved and
    /// [`Error::PageOutOfRange`].
    pub fn request(
        self: &Arc<Self>,
        index: usize,
        force: bool,
        original: bool,
    ) -> Result<(), Error> {
        let finished = {
            // One lock covers the state, its reset and the new job, so that of
            // two requests of a failed page only the first resets it.
            let mut core = self.core.locked();
            Self::check_index(&core, index)?;
            let state = core.states[index];
            let reset = (force && state == PageState::Finished) || state == PageState::Failed;
            if reset {
                // Leaving a final state reports nothing and completes nothing.
                Self::record_state(&mut core, index, PageState::None);
            } else if !force && state == PageState::Finished {
                drop(core);
                self.notify(&Event::PageReady { index });
                return Ok(());
            }
            let downloading = core.fetching == Fetching::Everything;
            if !downloading || reset {
                // The job of a page in a final state may have recorded its
                // outcome without its task having ended: it must not count as
                // the fetch of the reset page. A forced request replaces it
                // below.
                if reset
                    && !force
                    && let Some(job) = core.jobs.get(&index)
                {
                    job.cancel(Reason::ForceRetry);
                }
                self.launch_job(&mut core, index, force, original);
            }
            core.jobs.get(&index).map(Job::finished)
        };
        let queen = Arc::clone(self);
        self.runtime.spawn(async move {
            if let Some(finished) = finished {
                wait(finished).await;
            }
            if queen.page_state(index) == PageState::Finished {
                queen.notify(&Event::PageReady { index });
            }
        });
        Ok(())
    }

    /// Starts the job of page `index`. A forced request cancels a running job
    /// and starts another; otherwise a running job stays.
    pub(super) fn launch_job(
        self: &Arc<Self>,
        core: &mut Core,
        index: usize,
        force: bool,
        original: bool,
    ) {
        if core.stopped {
            return;
        }
        let current = core.jobs.get(&index);
        let active = current.is_some_and(Job::is_active);
        let skip_hath = force && !original && active;
        if force && let Some(job) = current {
            job.cancel(Reason::ForceRetry);
        }
        if !force && active {
            return;
        }
        let cancel = Cancel::new();
        let (done, finished) = watch::channel(false);
        core.jobs.insert(
            index,
            Job {
                cancel: cancel.clone(),
                finished,
            },
        );
        let queen = Arc::clone(self);
        let request = Request {
            force,
            original,
            skip_hath,
        };
        self.runtime.spawn(async move {
            let _finish = Finish(done);
            queen.run_job(index, request, &cancel).await;
        });
    }

    async fn run_job(&self, index: usize, request: Request, cancel: &Cancel) {
        let outcome = async {
            let _permit = cancel
                .run(self.semaphore.acquire())
                .await?
                .expect("the worker semaphore is never closed");
            fetch::run(self, index, request, cancel).await
        }
        .await;
        if let Err(reason) = outcome {
            let reading = self.core.locked().read_refs > 0;
            if reading && reason != Reason::ForceRetry {
                self.update_page_state(
                    index,
                    PageState::Failed,
                    Some(PageError::plain("Cancelled".to_owned())),
                );
            }
        }
    }

    pub(super) fn update_jobs(
        self: &Arc<Self>,
        core: &mut Core,
        list: &[usize],
        alive: &RangeInclusive<usize>,
    ) {
        if core.fetching == Fetching::Everything {
            return;
        }
        for (index, job) in &core.jobs {
            if !alive.contains(index) {
                job.cancel(Reason::Dropped);
            }
        }
        for &index in list {
            let stored = core.states[index] == PageState::Finished;
            let active = core.jobs.get(&index).is_some_and(Job::is_active);
            if !stored && !active {
                self.launch_job(core, index, false, false);
            }
        }
    }

    /// Starts every page; a later request starts a job only for a page it
    /// resets, see [`Queen::request`].
    pub(super) fn enter_download_mode(self: &Arc<Self>) {
        let mut core = self.core.locked();
        if core.stopped || core.fetching == Fetching::Everything {
            return;
        }
        let pages: Vec<usize> = (0..core.states.len()).collect();
        self.update_jobs(&mut core, &pages, &(0..=usize::MAX));
        core.fetching = Fetching::Everything;
    }
}
