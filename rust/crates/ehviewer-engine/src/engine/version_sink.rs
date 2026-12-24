//! The sink that learns about gallery versions from the answers the engine
//! reads.

use std::sync::Arc;

use ehviewer_domain::gallery_versions::VersionFact;
use ehviewer_locks::Locked;

use super::Engine;

/// Receives what the site's answers tell about gallery versions.
///
/// The engine calls it on the task that read an answer, before it returns the
/// answer; an implementation returns quickly and handles its own errors.
pub trait VersionSink: Send + Sync {
    /// Takes the facts of one answer, at least one.
    fn learned(&self, facts: &[VersionFact]);
}

impl Engine {
    /// Makes `sink` receive the version facts of every metadata answer and
    /// gallery page read from now on, replacing the sink set before; clones of
    /// the engine share it.
    pub fn set_version_sink(&self, sink: Arc<dyn VersionSink>) {
        *self.shared.versions.locked() = Some(sink);
    }

    pub(crate) fn report_versions(&self, facts: &[VersionFact]) {
        if facts.is_empty() {
            return;
        }
        let sink = self.shared.versions.locked().clone();
        if let Some(sink) = sink {
            sink.learned(facts);
        }
    }
}
