//! The value that holds the engine, the database and the settings.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard};

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryItemSummary};
use ehviewer_engine::Engine;
use ehviewer_locks::Locked;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::writer::Writer;
use tokio::sync::broadcast;

use crate::cache::SieveCache;
use crate::clock::Clock;
use crate::error::Error;
use crate::favorites::FavoriteStatus;
use crate::filters::Pattern;
use crate::settings::Settings;

/// How many loaded gallery detail pages stay cached.
const DETAIL_CACHE_SIZE: usize = 25;
/// How many visited galleries keep their listed summary.
const LISTED_CACHE_SIZE: usize = 25;
/// How many favorite status changes wait for a slow subscriber.
const STATUS_BACKLOG: usize = 64;

/// How many stored reading positions wait for a slow subscriber.
const READ_BACKLOG: usize = 16;

/// Cloneable handles shared with blocking tasks; [`Data`] dereferences to its
/// own.
#[derive(Clone)]
pub struct Handles {
    pub(crate) database: Arc<Mutex<Writer>>,
    pub(crate) settings: Settings,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) details: Arc<Mutex<SieveCache<i64, Arc<GalleryDetailPage>>>>,
    pub(crate) statuses: broadcast::Sender<FavoriteStatus>,
    /// Every comment filter pattern compiled so far, `None` for an invalid
    /// one. It has no bound: a comment pass walks the filters in the same
    /// order for every comment, so a cache smaller than the filter list would
    /// evict each pattern before its next use.
    pub(crate) comment_patterns: Arc<Mutex<HashMap<String, Option<Arc<Pattern>>>>>,
}

impl Handles {
    /// The database, for one synchronous operation; never held across an
    /// await.
    pub(crate) fn database(&self) -> MutexGuard<'_, Writer> {
        self.database.locked()
    }

    /// The gallery site the settings select.
    pub(crate) fn site(&self) -> Result<GallerySite, Error> {
        self.settings.gallery_site()
    }
}

/// Runs blocking storage or settings work off Tokio worker threads.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Interrupted)
}

/// The data services: the engine, the `EhDatabase` writer and the settings
/// around which the application's steps run.
///
/// Operations take `&self`; share a `Data` with an `Arc`. The database is
/// used one operation at a time.
pub struct Data {
    pub(crate) engine: Engine,
    shared: Handles,
    pub(crate) listed: Mutex<SieveCache<i64, GalleryItemSummary>>,
    /// Publishes each stored reading position as `(gallery, page)`.
    pub(crate) reads: broadcast::Sender<(i64, i32)>,
}

impl Deref for Data {
    type Target = Handles;

    fn deref(&self) -> &Handles {
        &self.shared
    }
}

impl Data {
    /// Data services over `engine`, the writer of the current `EhDatabase`,
    /// the settings `preferences` (a handle cloned from another part of the
    /// application sees the same content) and `clock`.
    #[must_use]
    pub fn new(
        engine: Engine,
        database: Writer,
        preferences: impl Into<SharedPreferences>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            engine,
            shared: Handles {
                database: Arc::new(Mutex::new(database)),
                settings: Settings::new(preferences),
                clock,
                details: Arc::new(Mutex::new(SieveCache::new(DETAIL_CACHE_SIZE))),
                statuses: broadcast::channel(STATUS_BACKLOG).0,
                comment_patterns: Arc::default(),
            },
            listed: Mutex::new(SieveCache::new(LISTED_CACHE_SIZE)),
            reads: broadcast::channel(READ_BACKLOG).0,
        }
    }

    pub(crate) fn handles(&self) -> Handles {
        self.shared.clone()
    }

    /// The site engine.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The settings.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }
}
