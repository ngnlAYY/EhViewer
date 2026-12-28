//! What is known of gallery versions, in a preferences file of its own.
//!
//! An uploader's update is another gallery on the site. A [`Versions`] keeps
//!
//! - for each gallery known to be replaced, the newest version of it,
//! - links `earlier -> newer` for the versions the user followed, which with
//!   the records tell a newer gallery the ones it succeeds,
//! - wishes to delete an earlier download once a newer one has finished,
//! - the last answer about deleting an earlier version, and
//! - the time of the last complete automatic check.
//!
//! All of it is one CBOR value in one file, written by the file's deferred
//! writer. The file is read at the first use; a file that is no preferences
//! document is removed, and a value that does not decode reads as nothing
//! known. While the file cannot be read, the store reads as empty, keeps
//! nothing and writes nothing. The counts of records, links and wishes and the
//! length of a token are bounded; the oldest record and the oldest link without
//! a wish go first.
//!
//! [`Versions::check`] asks the site about galleries at a bounded pace, which
//! other readers of the site share through [`Versions::turn`].

mod check;
mod file;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ehviewer_domain::gallery_versions::{VersionFact, VersionKey};
use ehviewer_domain::session::GallerySite;
use ehviewer_engine::{Engine, VersionSink};
use ehviewer_locks::Locked;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_preferences::store;

pub use check::{CheckRun, CheckStep, PaceTurn};

use check::Pacer;
use file::State;

use crate::error::Error;

const KEY: &str = "GalleryVersions";

/// The version store; clones share its content, its file and the pace of its
/// checks. Only one store, with its clones, may be open on a file.
#[derive(Clone)]
pub struct Versions {
    store: Arc<Store>,
    pacer: Arc<tokio::sync::Mutex<Pacer>>,
}

struct Store {
    path: PathBuf,
    file: SharedPreferences,
    /// The content, once the file has been read.
    state: Mutex<Option<State>>,
    /// Held while a wish is changed and written, so a failed write takes back
    /// its own change only.
    wishing: Mutex<()>,
}

impl Versions {
    /// The store in the file at `path`, which is not read yet.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        Self {
            store: Arc::new(Store {
                file: SharedPreferences::deferred(&path),
                path,
                state: Mutex::new(None),
                wishing: Mutex::new(()),
            }),
            pacer: Arc::default(),
        }
    }

    /// The newest version of each of `galleries` that is known to be replaced.
    #[must_use]
    pub fn newer(&self, galleries: &[i64]) -> HashMap<i64, VersionKey> {
        let asked: HashSet<i64> = galleries.iter().copied().collect();
        self.read(|state| state.newer(&asked))
    }

    /// Records that the user went from `earlier` to its version `newer`. A
    /// gallery does not succeed itself.
    pub fn follow(&self, earlier: i64, newer: i64) {
        self.record(|state| state.follow(earlier, newer));
    }

    /// The galleries `newer` succeeds, at most 16, each once, nearest first,
    /// which is highest identifier first: those linked to it or recorded as
    /// replaced by it, and those these succeed in turn.
    #[must_use]
    pub fn ancestors(&self, newer: i64) -> Vec<i64> {
        self.read(|state| state.ancestors(newer))
    }

    /// Stores the wish to delete the download of `earlier`, added at `added`,
    /// once `newer` has finished, in place of any other wish about `earlier`.
    /// The file holds the wish on return; this waits for the disk.
    ///
    /// # Errors
    /// The errors of reading and writing the file, and [`Error::InvalidInput`]
    /// for a gallery that replaces itself or when no more wishes fit. The
    /// wishes are then as they were. A write of another change can have put
    /// the new wish in the file before the failure; a restart before the next
    /// successful write then brings it back.
    pub fn set_wish(&self, earlier: i64, newer: i64, added: i64) -> Result<(), Error> {
        let _wishing = self.store.wishing.locked();
        let previous = self
            .store
            .update(|state| state.wish(earlier, newer, added))??;
        if let Err(error) = self.store.file.flush() {
            // A wish that was reported as failed deletes nothing later.
            self.record(|state| state.restore_wish(earlier, previous));
            return Err(error.into());
        }
        Ok(())
    }

    /// Forgets the wish about `earlier`. The file holds none on return; this
    /// waits for the disk.
    ///
    /// # Errors
    /// The errors of reading and writing the file. After a failed write the
    /// wish is forgotten here; the file holds it until a write succeeds, and a
    /// restart before that brings it back.
    pub fn clear_wish(&self, earlier: i64) -> Result<(), Error> {
        let _wishing = self.store.wishing.locked();
        self.store
            .update(|state| state.restore_wish(earlier, None))?;
        self.store.file.flush()?;
        Ok(())
    }

    /// The wishes as `(earlier, newer, added)`, oldest first.
    #[must_use]
    pub fn wishes(&self) -> Vec<(i64, i64, i64)> {
        self.read(|state| state.wishes().to_vec())
    }

    /// The last answer to whether the earlier version is to be deleted once
    /// the newer one has finished; no before the first.
    #[must_use]
    pub fn delete_earlier_answer(&self) -> bool {
        self.read(|state| state.delete_earlier)
    }

    /// Remembers the answer; it is written behind the caller.
    pub fn set_delete_earlier_answer(&self, delete: bool) {
        self.record(|state| state.delete_earlier = delete);
    }

    /// When the last complete automatic check of the downloads ended, in
    /// milliseconds since the Unix epoch; `None` when none has.
    #[must_use]
    pub fn last_automatic_check(&self) -> Option<i64> {
        self.read(|state| state.checked)
    }

    /// Records a complete automatic check that ended at `at`, in milliseconds
    /// since the Unix epoch; it is written behind the caller.
    pub fn set_last_automatic_check(&self, at: i64) {
        self.record(|state| state.checked = Some(at));
    }

    /// One request's turn at the pace of the checks: it waits for the turns
    /// ahead and the pause the pace calls for. The request is to be sent while
    /// the turn is held. A dropped wait counts nothing. It needs a Tokio runtime
    /// with a timer.
    pub async fn turn(&self) -> PaceTurn {
        Pacer::turn(Arc::clone(&self.pacer)).await
    }

    /// Returns once the file holds every change made before the call.
    ///
    /// # Errors
    /// The error of writing the file.
    pub fn flush(&self) -> Result<(), Error> {
        Ok(self.store.file.flush()?)
    }

    /// A check of `galleries` for newer versions on `site`: each identifier
    /// once, and none without a token. What the check learns reaches the store
    /// through the sink of `engine`, which must be this store.
    #[must_use]
    pub fn check(&self, engine: Engine, site: GallerySite, galleries: Vec<VersionKey>) -> CheckRun {
        CheckRun::new(Arc::clone(&self.pacer), engine, site, galleries)
    }

    fn read<T: Default>(&self, read: impl FnOnce(&State) -> T) -> T {
        let mut cache = self.store.state.locked();
        match self.store.load(&mut cache) {
            Ok(state) => read(state),
            Err(error) => {
                log::error!("gallery versions: {error}");
                T::default()
            }
        }
    }

    /// Changes the content and has it written later.
    fn record<T>(&self, edit: impl FnOnce(&mut State) -> T) {
        if let Err(error) = self.store.update(edit) {
            log::error!("gallery versions: {error}");
        }
    }
}

impl VersionSink for Versions {
    fn learned(&self, facts: &[VersionFact]) {
        self.record(|state| {
            for fact in facts {
                state.learn(fact);
            }
        });
    }
}

impl Store {
    /// The content, read from the file unless a read has succeeded.
    fn load<'a>(&self, cache: &'a mut Option<State>) -> Result<&'a mut State, store::Error> {
        let state = match cache.take() {
            Some(state) => state,
            None => self.stored()?,
        };
        Ok(cache.insert(state))
    }

    fn stored(&self) -> Result<State, store::Error> {
        match self
            .file
            .with(|preferences| State::decode(preferences.get(KEY)))
        {
            Err(store::Error::Corrupt(error)) => {
                log::error!("gallery versions: {error} The file is removed.");
                match fs::remove_file(&self.path) {
                    Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
                    _ => Ok(State::default()),
                }
            }
            stored => stored,
        }
    }

    /// Applies `edit`, keeps the bounds and hands a changed content to the
    /// writer. A content that cannot be read is not replaced.
    fn update<T>(&self, edit: impl FnOnce(&mut State) -> T) -> Result<T, store::Error> {
        let mut cache = self.state.locked();
        let state = self.load(&mut cache)?;
        let result = edit(state);
        state.bound();
        let value = Value::Bytes(state.encode());
        self.file
            .change(|preferences| preferences.set(KEY.to_owned(), value))?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
