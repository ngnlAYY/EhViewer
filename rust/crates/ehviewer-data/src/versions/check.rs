//! The check for newer versions the user asks for: one request of the metadata
//! API per step, at a pace that all checks of a store share.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_domain::session::GallerySite;
use ehviewer_engine::{Engine, Error};
use ehviewer_net::engine_decision::{
    METADATA_ITEMS_PER_REQUEST, METADATA_WAVE_DELAY_MILLIS, VERSION_REQUESTS_PER_WAVE,
};
use tokio::sync::{Mutex, OwnedMutexGuard};
use tokio::time::{Instant, sleep_until};

const PAUSE: Duration = Duration::from_millis(METADATA_WAVE_DELAY_MILLIS);

/// A wave of requests, then a pause; a pause without requests starts a new
/// wave.
#[derive(Default)]
pub(super) struct Pacer {
    sent: usize,
    /// When the last request ended or was abandoned.
    idle_since: Option<Instant>,
}

/// One request's turn at the pace the version checks and judgements share.
/// The request is sent while it is held, and dropping it ends the request for
/// the pace.
pub struct PaceTurn(OwnedMutexGuard<Pacer>);

impl Pacer {
    /// Waits for the turns ahead and the pause the pace calls for, and counts a
    /// request. A dropped wait counts nothing.
    pub(super) async fn turn(pacer: Arc<Mutex<Self>>) -> PaceTurn {
        let mut pacer = pacer.lock_owned().await;
        if let Some(since) = pacer.idle_since {
            if pacer.sent >= VERSION_REQUESTS_PER_WAVE {
                sleep_until(since + PAUSE).await;
            }
            if since.elapsed() >= PAUSE {
                pacer.sent = 0;
            }
        }
        pacer.sent += 1;
        PaceTurn(pacer)
    }
}

impl Drop for PaceTurn {
    fn drop(&mut self) {
        self.0.idle_since = Some(Instant::now());
    }
}

/// How far a check has come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckStep {
    /// The galleries asked about so far.
    pub done: usize,
    /// The galleries of the check.
    pub total: usize,
    /// How many of those asked about so far the site refused to describe.
    pub refused: usize,
}

/// A check in progress. Dropping it, or the future of a step, cancels: no
/// request is sent afterwards.
pub struct CheckRun {
    pacer: Arc<Mutex<Pacer>>,
    engine: Engine,
    site: GallerySite,
    galleries: Vec<VersionKey>,
    done: usize,
    refused: Vec<i64>,
}

impl CheckRun {
    pub(super) fn new(
        pacer: Arc<tokio::sync::Mutex<Pacer>>,
        engine: Engine,
        site: GallerySite,
        mut galleries: Vec<VersionKey>,
    ) -> Self {
        let mut seen = HashSet::new();
        galleries.retain(|gallery| !gallery.token.is_empty() && seen.insert(gallery.gallery_id));
        Self {
            pacer,
            engine,
            site,
            galleries,
            done: 0,
            refused: Vec::new(),
        }
    }

    /// The galleries asked about so far that the site refused to describe.
    #[must_use]
    pub fn refused(&self) -> &[i64] {
        &self.refused
    }

    /// Asks about the next galleries with one request, after the checks ahead
    /// of this one and the pause the pace calls for; `None` when the check is
    /// over. A step whose future is dropped does not count: the next one asks
    /// about the same galleries. It needs a Tokio runtime with a timer.
    ///
    /// # Errors
    /// The error of [`Engine::versions`], which ends the check; what earlier
    /// steps learned stays.
    pub async fn step(&mut self) -> Option<Result<CheckStep, Error>> {
        if self.done == self.galleries.len() {
            return None;
        }
        let end = self
            .galleries
            .len()
            .min(self.done + METADATA_ITEMS_PER_REQUEST);
        let batch = &self.galleries[self.done..end];
        let answer = {
            // Held through the request, so that checks take turns.
            let _turn = Pacer::turn(Arc::clone(&self.pacer)).await;
            self.engine.versions(self.site, batch).await
        };
        match answer {
            Ok(answer) => {
                self.refused.extend(
                    batch
                        .iter()
                        .map(|gallery| gallery.gallery_id)
                        .filter(|gallery| answer.refused.contains(gallery)),
                );
                self.done = end;
                Some(Ok(CheckStep {
                    done: end,
                    total: self.galleries.len(),
                    refused: self.refused.len(),
                }))
            }
            Err(error) => {
                self.done = self.galleries.len();
                Some(Err(error))
            }
        }
    }
}
