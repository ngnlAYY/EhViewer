//! Page jobs: one task per page, on a bounded number of workers.

use std::ops::RangeInclusive;
use std::sync::Arc;

use tokio::sync::watch;

use super::cancel::{Cancel, Reason};
use super::{Core, Fetching, Queen, fetch};
use crate::error::PageError;
use crate::event::PageState;
use ehviewer_locks::Locked;

/// What a request asks of its job.
#[derive(Clone, Copy, Debug)]
pub(super) struct Request {
    pub(super) force: bool,
    pub(super) original: bool,
    /// Whether a running attempt was replaced, so the first attempt only
    /// collects the key that skips the failing server.
    pub(super) skip_hath: bool,
}

/// A running or finished page job.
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

    /// A handle that resolves when the job has ended.
    pub(super) fn finished(&self) -> watch::Receiver<bool> {
        self.finished.clone()
    }
}

/// Waits until the job behind `finished` has ended.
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

    /// Launches the pages of `list` that are not stored and have no running
    /// job, and cancels the jobs outside `alive`. Download mode runs every page
    /// already, so nothing changes there.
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

    /// Starts every page; later requests only wait for their page's job.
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
