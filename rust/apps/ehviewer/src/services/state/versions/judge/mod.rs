//! The judgement of whether a newer version of a gallery can be updated from
//! the downloads of its earlier versions, for the screens.

use std::collections::{BTreeMap, HashMap};
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};

use ehviewer_data::versions::Versions;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};
use ehviewer_download::Library;
use ehviewer_download::update::{CompareError, Newer, Pace, Turn, compare};
use ehviewer_locks::Locked;
use ehviewer_spider::Registry;

/// Held by the judgement of one gallery.
type Gate = tokio::sync::Mutex<()>;

/// Judges updates. Judgements of one gallery run one after the other, so the
/// later one finds the tokens the earlier one read and requests none twice.
pub struct Judgements {
    library: Arc<Library>,
    registry: Arc<Registry>,
    versions: Versions,
    gates: Mutex<HashMap<i64, Weak<Gate>>>,
}

/// The pace of the version checks.
struct Shared<'a>(&'a Versions);

impl Pace for Shared<'_> {
    fn turn(&self) -> Pin<Box<dyn Future<Output = Turn> + Send + '_>> {
        Box::pin(async move { Box::new(self.0.turn().await) as Turn })
    }
}

impl Judgements {
    pub(in crate::services) fn new(
        library: Arc<Library>,
        registry: Arc<Registry>,
        versions: Versions,
    ) -> Arc<Self> {
        Arc::new(Self {
            library,
            registry,
            versions,
            gates: Mutex::default(),
        })
    }

    /// Whether the download of `newer` can take pages from the downloads of
    /// its earlier versions, as [`compare`] judges it: `pages` is its page
    /// count and `known` its page tokens by page from zero, as far as the
    /// caller has them. Requests keep the pace of the version checks.
    /// Dropping the future stops them.
    ///
    /// It runs inside the services' runtime.
    ///
    /// # Errors
    /// [`CompareError`]; a failure is no verdict.
    pub async fn judge(
        &self,
        newer: &VersionKey,
        pages: Option<usize>,
        known: &BTreeMap<i32, String>,
        depth: Depth,
    ) -> Result<Reuse, CompareError> {
        let gate = self.gate(newer.gallery_id);
        let _turn = gate.lock().await;
        let newer = Newer {
            key: newer,
            pages,
            known,
        };
        compare(
            &self.library,
            &self.registry,
            newer,
            depth,
            &Shared(&self.versions),
        )
        .await
    }

    /// The listed downloads that are earlier versions of `gallery_id`, nearest
    /// first: those a download of it takes pages from. It reads no download
    /// directory; the first call of a process may read the version file.
    #[must_use]
    pub fn earlier_downloads(&self, gallery_id: i64) -> Vec<i64> {
        self.library.earlier_downloads(gallery_id)
    }

    fn gate(&self, gallery_id: i64) -> Arc<Gate> {
        let mut gates = self.gates.locked();
        gates.retain(|_, gate| gate.strong_count() > 0);
        if let Some(gate) = gates.get(&gallery_id).and_then(Weak::upgrade) {
            return gate;
        }
        let gate = Arc::new(Gate::new(()));
        gates.insert(gallery_id, Arc::downgrade(&gate));
        gate
    }
}

#[cfg(test)]
mod tests;
