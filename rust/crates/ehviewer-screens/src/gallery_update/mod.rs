//! The update of a downloaded gallery to a newer version: one dialog that the
//! downloads and the detail screen share.
//!
//! Opening it reads the newer gallery's summary and judges with the exact
//! depth which pages can be kept. Closing it, and leaving the screen, stop
//! that work. Confirming records the link from the earlier gallery, remembers
//! the answer about deleting the earlier download and hands the newer gallery
//! to the screen's [`GalleryActions`], which starts its download and, once it
//! has started, applies the answer. A dialog that is open ignores a second
//! request to open it.

use std::collections::BTreeMap;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};
use tokio::runtime::Handle;

use crate::env::{Failure, JudgeError, Versions};
use crate::gallery_actions::GalleryActions;
use crate::navigator::Context;
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// How far the dialog has come.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum State {
    /// The newer gallery is read and judged.
    Checking,
    /// The newer gallery is known and the update is offered, with the verdict
    /// or with why there is none.
    Offered(Result<Reuse, Failure>),
    /// The newer gallery could not be read, so nothing is offered.
    Failed(Failure),
}

/// What the dialog shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// How far it has come.
    pub state: State,
    /// Whether the box to delete the earlier version is checked.
    pub delete: bool,
}

/// A verdict the dialog reached.
pub(crate) struct Judged {
    pub earlier: i64,
    pub newer: VersionKey,
    pub reuse: Reuse,
}

type Outcome = Result<(GalleryItemSummary, Result<Reuse, Failure>), Failure>;

struct Open {
    /// The downloaded gallery the update is from.
    earlier: i64,
    delete: bool,
    /// The work in flight; dropping it aborts it.
    work: Option<Scope<Box<Outcome>>>,
    outcome: Option<Box<Outcome>>,
}

/// The update dialog of one screen.
pub struct GalleryUpdate {
    versions: Arc<dyn Versions>,
    handle: Handle,
    changes: Changes,
    open: Option<Open>,
}

impl GalleryUpdate {
    pub(crate) fn new(context: &Context) -> Self {
        Self {
            versions: context.env.versions(),
            handle: context.env.handle(),
            changes: context.changes.clone(),
            open: None,
        }
    }

    /// What the dialog shows; `None` while it is closed.
    #[must_use]
    pub fn view(&self) -> Option<View> {
        let open = self.open.as_ref()?;
        let state = match open.outcome.as_deref() {
            None => State::Checking,
            Some(Ok((_, verdict))) => State::Offered(verdict.clone()),
            Some(Err(failure)) => State::Failed(failure.clone()),
        };
        Some(View {
            state,
            delete: open.delete,
        })
    }

    /// Opens the dialog for the update of the download `earlier` to
    /// `newer`; `known` holds the page tokens of `newer` the screen has.
    pub(crate) fn open(&mut self, earlier: i64, newer: VersionKey, known: BTreeMap<i32, String>) {
        if self.open.is_some() {
            return;
        }
        let versions = Arc::clone(&self.versions);
        let mut work = Scope::new(self.handle.clone());
        let _ = work.spawn(&Slot::default(), async move {
            let outcome = match versions.newest_summary(newer.clone()).await {
                Ok(summary) => {
                    let key = VersionKey {
                        gallery_id: summary.gallery_id,
                        token: summary.token.clone(),
                    };
                    // The tokens are of the version that was asked for.
                    let known = if key == newer { known } else { BTreeMap::new() };
                    let pages = usize::try_from(summary.page_count)
                        .ok()
                        .filter(|&pages| pages > 0);
                    let verdict = versions
                        .judge(key, pages, known, Depth::Exact)
                        .await
                        .map_err(JudgeError::into_failure);
                    Ok((summary, verdict))
                }
                Err(failure) => Err(failure),
            };
            Box::new(outcome)
        });
        self.open = Some(Open {
            earlier,
            delete: self.versions.delete_earlier_answer(),
            work: Some(work),
            outcome: None,
        });
        self.changes.bump();
    }

    /// The downloaded gallery of the open dialog.
    pub(crate) fn earlier(&self) -> Option<i64> {
        self.open.as_ref().map(|open| open.earlier)
    }

    /// Takes the result of the work; the verdict, when it brought one.
    pub(crate) fn pump(&mut self) -> Option<Judged> {
        let open = self.open.as_mut()?;
        let outcome = open.work.as_mut()?.try_next()?;
        open.work = None;
        let judged = match outcome.as_ref() {
            Ok((summary, Ok(reuse))) => Some(Judged {
                earlier: open.earlier,
                newer: VersionKey {
                    gallery_id: summary.gallery_id,
                    token: summary.token.clone(),
                },
                reuse: *reuse,
            }),
            _ => None,
        };
        open.outcome = Some(outcome);
        self.changes.bump();
        judged
    }

    /// Closes the dialog and stops its work.
    pub(crate) fn close(&mut self) {
        if self.open.take().is_some() {
            self.changes.bump();
        }
    }

    fn set_delete(&mut self, delete: bool) {
        if let Some(open) = &mut self.open {
            open.delete = delete;
            self.changes.bump();
        }
    }

    fn confirm(&mut self, actions: &mut GalleryActions) {
        let offered = self
            .open
            .as_ref()
            .is_some_and(|open| matches!(open.outcome.as_deref(), Some(Ok(_))));
        if !offered {
            return;
        }
        let Some(open) = self.open.take() else {
            return;
        };
        let Some(Ok((summary, _))) = open.outcome.map(|outcome| *outcome) else {
            return;
        };
        self.versions.follow(open.earlier, summary.gallery_id);
        self.versions.set_delete_earlier_answer(open.delete);
        actions.update(summary, open.earlier, open.delete);
        self.changes.bump();
    }
}

/// The inputs of the update dialog of a screen.
pub struct Inputs<'a> {
    pub(crate) dialog: &'a mut GalleryUpdate,
    pub(crate) actions: &'a mut GalleryActions,
}

impl Inputs<'_> {
    /// The box to delete the earlier version was set.
    pub fn set_delete(&mut self, delete: bool) {
        self.dialog.set_delete(delete);
    }

    /// The update was confirmed; ignored while nothing is offered.
    pub fn confirm(&mut self) {
        self.dialog.confirm(self.actions);
    }

    /// The dialog was cancelled or dismissed.
    pub fn dismiss(&mut self) {
        self.dialog.close();
    }
}
