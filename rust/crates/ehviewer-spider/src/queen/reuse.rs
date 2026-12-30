//! Pages taken from the earlier versions of the gallery, and the state of a
//! page that is stored.

use std::sync::{Arc, Mutex};

use ehviewer_locks::Locked;

use super::cancel::{Cancel, Reason};
use super::{Queen, blocking};
use crate::error::{Failure, PageError};
use crate::event::PageState;
use crate::storage::StoredPages;

/// What the download library answered: nothing until it was asked, then the
/// stored pages when an earlier version has some.
type Answer = Option<Option<Arc<dyn StoredPages>>>;

/// The stored pages of the earlier versions, asked for once per download run.
#[derive(Clone, Default)]
pub(super) struct Earlier(Arc<Mutex<Answer>>);

impl Earlier {
    /// Drops what was found; the next download run asks again.
    pub(super) fn forget(&self) {
        *self.0.locked() = None;
    }

    /// Whether pages of earlier versions are at hand.
    pub(super) fn active(&self) -> bool {
        matches!(*self.0.locked(), Some(Some(_)))
    }
}

/// What became of a page that a job stored.
pub(super) enum Settled {
    /// The page is finished or failed.
    Done,
    /// The directory that held the page is gone; the page has to be fetched.
    Gone,
}

impl Queen {
    /// Stores page `index` from a page of an earlier version with `token`, when
    /// the queen is downloading and there is one. A job that is cancelled
    /// meanwhile ends here, once the copy has stopped.
    pub(super) async fn reuse(
        &self,
        index: usize,
        token: &str,
        original: bool,
        cancel: &Cancel,
    ) -> Result<bool, Reason> {
        let den = Arc::clone(&self.den);
        let earlier = self.earlier.clone();
        let downloads = Arc::clone(&self.services.downloads);
        let summary = self.gallery().summary;
        let token = token.to_owned();
        let job = cancel.clone();
        // Awaited to its end, also when the job is cancelled, so nothing writes
        // into the directory after the job.
        let reused = blocking(move || {
            if !den.downloading() {
                return false;
            }
            let pages = earlier
                .0
                .locked()
                .get_or_insert_with(|| downloads.earlier_pages(&summary))
                .clone();
            pages.is_some_and(|pages| {
                den.reuse(index, &token, original, pages.as_ref(), &|| {
                    job.reason().is_some()
                })
            })
        })
        .await;
        if let Some(reason) = cancel.reason() {
            return Err(reason);
        }
        Ok(reused.unwrap_or(false))
    }

    /// Marks a page finished once it is where the queen keeps its pages. In
    /// download mode the file is made sure of in the directory, copied from the
    /// read cache when the transfer began before the download did; a page that
    /// cannot be stored there fails. `forgotten` is what the den counted when
    /// the job began. A job that another has followed records nothing.
    pub(super) async fn settle_finished(
        &self,
        index: usize,
        forgotten: u64,
        cancel: &Cancel,
    ) -> Settled {
        loop {
            let epoch = self.den.epoch();
            let den = Arc::clone(&self.den);
            let looked = blocking(move || {
                let stored = if den.downloading() || den.forgotten() != forgotten {
                    den.contains(index)?
                } else {
                    true
                };
                Ok((stored, den.downloading()))
            })
            .await
            .and_then(|looked: std::io::Result<_>| looked);
            let (state, error) = match looked {
                Ok((true, _)) => (PageState::Finished, None),
                Ok((false, true)) => (PageState::Failed, Some(Failure::NotSaved.page_error())),
                Ok((false, false)) => return Settled::Gone,
                Err(error) => (PageState::Failed, Some(storage(error))),
            };
            // A change of the mode or the directory since the look asks for
            // another one.
            let mut superseded = false;
            let recorded = self.update_page_state_if(index, state, error, |core| {
                superseded = core.superseded(index, cancel);
                !superseded && self.den.epoch() == epoch
            });
            if recorded || superseded {
                return Settled::Done;
            }
        }
    }

    /// Lets go of the download directory, which is about to be removed. Pages
    /// that are not in the read cache are not stored any more; a request
    /// fetches them again.
    pub(crate) fn let_go_of_directory(&self) {
        self.den.forget_directory();
        self.earlier.forget();
        let mut core = self.core.locked();
        for index in 0..core.states.len() {
            if core.states[index] == PageState::Finished && !self.den.cached(index) {
                Self::record_state(&mut core, index, PageState::None);
            }
        }
        Self::leave_download_mode(&mut core);
    }
}

fn storage(error: std::io::Error) -> PageError {
    Failure::Storage(error).page_error()
}
