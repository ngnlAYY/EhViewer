//! Page jobs: one task per page, on a bounded number of workers.

use std::ops::RangeInclusive;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tokio::sync::watch;

use super::cancel::{Cancel, Reason};
use super::reuse::Settled;
use super::workers::{Place, Worker};
use super::{Core, Fetching, Queen, blocking, fetch};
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
    /// The failed metadata reads at the launch, see [`Queen::recover_info`].
    pub(super) unread: u64,
}

pub(super) struct Job {
    cancel: Cancel,
    finished: watch::Receiver<bool>,
}

impl Core {
    /// Whether another job has taken the place of the job of `cancel` on page
    /// `index`.
    pub(super) fn superseded(&self, index: usize, cancel: &Cancel) -> bool {
        self.jobs
            .get(&index)
            .is_some_and(|job| !job.cancel.is(cancel))
    }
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
    /// Tells which page a reader that preloads `window` pages has on screen:
    /// while that reader holds its reference, a worker that frees takes this
    /// page's job first, then those of the pages around it. Ignored without a
    /// reading reference.
    pub fn show(&self, index: usize, window: usize) {
        let core = self.core.locked();
        if core.read_refs > 0 {
            self.workers.show(index, window);
        }
    }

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
        if !force {
            self.reset_evicted(&[index]);
        }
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
            unread: self.unread.load(Ordering::SeqCst),
        };
        // Joined here, so that jobs queue in the order they are launched.
        let place = self.workers.join(index, force);
        self.runtime.spawn(async move {
            let _finish = Finish(done);
            queen.run_job(index, request, &cancel, place).await;
        });
    }

    async fn run_job(&self, index: usize, request: Request, cancel: &Cancel, place: Place) {
        let outcome = async {
            let worker = self.worker_unless_stored(index, request.force, cancel, place);
            let Some(_worker) = worker.await? else {
                return Ok(());
            };
            fetch::run(self, index, request, cancel).await
        }
        .await;
        if let Err(reason) = outcome
            && reason != Reason::ForceRetry
        {
            // A job that another has followed leaves the page to that one.
            self.update_page_state_if(
                index,
                PageState::Failed,
                Some(PageError::plain("Cancelled".to_owned())),
                |core| {
                    let job = core.jobs.get(&index);
                    core.read_refs > 0 && job.is_some_and(|job| job.cancel.is(cancel))
                },
            );
        }
    }

    /// Waits for the job's worker. A job that is not forced looks meanwhile
    /// whether its page is stored; if it is, the page is settled without a
    /// worker and there is none to wait for.
    async fn worker_unless_stored(
        &self,
        index: usize,
        force: bool,
        cancel: &Cancel,
        mut place: Place,
    ) -> Result<Option<Worker>, Reason> {
        let mut look = !force;
        loop {
            let forgotten = self.den.forgotten();
            tokio::select! {
                biased;
                reason = cancel.cancelled() => return Err(reason),
                worker = place.worker() => return worker.map(Some).ok_or(Reason::Dropped),
                () = self.found_stored(index), if look => {}
            }
            look = false;
            // A page whose directory went in between waits on for its worker.
            let settled = self.settle_finished(index, forgotten, cancel).await;
            if matches!(settled, Settled::Done) {
                return Ok(None);
            }
        }
    }

    /// Returns when page `index` is stored, and never when it is not or cannot
    /// be looked up.
    async fn found_stored(&self, index: usize) {
        if let Ok(permit) = Arc::clone(&self.checks).acquire_owned().await {
            let den = Arc::clone(&self.den);
            let found = blocking(move || {
                // Held by the look itself, which outlives a job that stops
                // waiting for it.
                let _permit = permit;
                den.find_stored(index)
            })
            .await;
            if matches!(found, Ok(Ok(true))) {
                return;
            }
        }
        std::future::pending::<()>().await;
    }

    /// The read cache evicts pages: a finished one of `pages` that is not
    /// stored any more is reset, so that it is fetched again. A download keeps
    /// its pages in the directory, so this is for read mode only. The pages
    /// are looked for without the lock of the states.
    pub(super) fn reset_evicted(&self, pages: &[usize]) {
        if self.den.downloading() {
            return;
        }
        let finished: Vec<usize> = {
            let core = self.core.locked();
            let finished = |index: &usize| core.states.get(*index) == Some(&PageState::Finished);
            pages.iter().copied().filter(finished).collect()
        };
        for index in finished {
            if !matches!(self.den.find_stored(index), Ok(false)) {
                continue;
            }
            let mut core = self.core.locked();
            if core.fetching != Fetching::Everything && core.states[index] == PageState::Finished {
                Self::record_state(&mut core, index, PageState::None);
                // Its task may not have ended: it must not count as the fetch
                // of the reset page.
                if let Some(job) = core.jobs.get(&index) {
                    job.cancel(Reason::ForceRetry);
                }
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
