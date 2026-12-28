//! What the screens need of the host about gallery versions: which galleries
//! have a newer one, the check that asks the site, and what a newer gallery
//! takes over from an earlier one.

use std::collections::{BTreeMap, HashMap};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};

use super::{Borrowed, Failure, Work};

/// The galleries a check asks about.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CheckScope {
    /// These galleries, as `(gallery, token)`.
    Galleries(Vec<(i64, String)>),
    /// Every gallery of the history.
    History,
    /// Every local favorite.
    LocalFavorites,
}

/// How far a check has come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckStep {
    /// The galleries asked about so far.
    pub done: usize,
    /// The galleries of the check.
    pub total: usize,
    /// How many of those asked about the site refused to describe.
    pub refused: usize,
    /// How many of the described ones, those asked about and not refused,
    /// are known to have a newer version.
    pub newer: usize,
}

/// A check for newer versions in progress. Dropping it, or the future of
/// [`next`](Self::next), cancels it: no request is sent afterwards.
pub trait CheckFeed: Send {
    /// The first call reads the galleries and tells how many there are, none
    /// of them asked about. Each later call asks the site about more of them,
    /// at the pace all checks share;
    /// `None` once the check is over, which is at once when there is nothing
    /// to ask about. A failure ends the check, and what was learned stays. It
    /// is polled on the runtime of [`Env::handle`](super::Env::handle).
    fn next(&mut self) -> Borrowed<'_, Option<Result<CheckStep, Failure>>>;
}

/// Why a judgement gave no verdict.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JudgeError {
    /// Something about the judged galleries; another judgement may succeed.
    Gallery(Failure),
    /// The site or the connection fails, so further judgements would too.
    Site(Failure),
}

impl JudgeError {
    /// The failure to show.
    #[must_use]
    pub fn into_failure(self) -> Failure {
        match self {
            Self::Gallery(failure) | Self::Site(failure) => failure,
        }
    }
}

/// What a newer version takes over from the nearest earlier version that is
/// in the download list.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Inherited {
    /// The label of that download, `Some(None)` for the default group;
    /// `None` when there is no earlier download or its label is gone.
    pub label: Option<Option<String>>,
    /// The gallery and the shown title of that download.
    pub earlier: Option<(i64, String)>,
}

/// The versions' side of the host.
pub trait Versions: Send + Sync {
    /// The newest version of each of `galleries` that is known to have a
    /// newer one.
    fn newer(&self, galleries: &[i64]) -> HashMap<i64, VersionKey>;

    /// The listed downloads that are earlier versions of `gallery_id`,
    /// nearest first. The first call of a process may read a file.
    fn earlier_downloads(&self, gallery_id: i64) -> Vec<i64>;

    /// The summary of `newer`, from its cached detail page, else from the
    /// metadata API; of a still newer version when one is known by then.
    fn newest_summary(&self, newer: VersionKey) -> Work<Result<GalleryItemSummary, Failure>>;

    /// Judges whether the download of `newer` can take pages from the
    /// downloads of its earlier versions: `pages` is its page count and
    /// `known` its page tokens by page from zero, as far as the caller has
    /// them. Dropping the work stops its requests. It is polled on the runtime
    /// of [`Env::handle`](super::Env::handle).
    fn judge(
        &self,
        newer: VersionKey,
        pages: Option<usize>,
        known: BTreeMap<i32, String>,
        depth: Depth,
    ) -> Work<Result<Reuse, JudgeError>>;

    /// The last answer of the update dialog about deleting the earlier
    /// version; no before the first.
    fn delete_earlier_answer(&self) -> bool;

    /// Remembers that answer.
    fn set_delete_earlier_answer(&self, delete: bool);

    /// Whether the last complete automatic check of the downloads is 24 hours
    /// old or more, or none has completed.
    fn automatic_check_due(&self) -> bool;

    /// Records that an automatic check of the downloads completed now.
    fn automatic_check_done(&self);

    /// A check of the galleries of `scope` on the selected site. It asks
    /// nothing until its first [`CheckFeed::next`].
    fn check(&self, scope: CheckScope) -> Box<dyn CheckFeed>;

    /// Records that the user went from `earlier` to its version `newer`.
    fn follow(&self, earlier: i64, newer: i64);

    /// Gives `newer`, when it has no reading position, the one of the nearest
    /// earlier version that has one. The visit to `newer` must have been
    /// recorded before the call.
    fn adopt(&self, newer: i64) -> Work<()>;

    /// What `newer` takes over from an earlier download.
    fn inherited(&self, newer: i64) -> Inherited;

    /// Stores what the user chose about the download of `earlier`: with
    /// `delete`, it and its files are deleted once the download of `newer`
    /// has finished, at once when it already has; without, it stays. The
    /// choice is applied even when the work is dropped.
    ///
    /// The failure says the choice is not stored. A choice to delete then
    /// deletes nothing in this process, and a choice to keep holds in this
    /// process; after a restart, the file may still hold the wish that was to
    /// be stored or withdrawn.
    fn answer_replacement(
        &self,
        earlier: i64,
        newer: i64,
        delete: bool,
    ) -> Work<Result<(), Failure>>;
}
