//! The value that holds the engine, the database and the settings.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryItemSummary};
use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::writer::Writer;
use tokio::sync::broadcast;

use crate::cache::SieveCache;
use crate::clock::Clock;
use crate::error::Error;
use crate::favorites::FavoriteStatus;
use crate::settings::Settings;

/// How many loaded gallery detail pages stay cached.
const DETAIL_CACHE_SIZE: usize = 25;
/// How many visited galleries keep their listed summary.
const LISTED_CACHE_SIZE: usize = 25;
/// How many favorite status changes wait for a slow subscriber.
const STATUS_BACKLOG: usize = 64;

/// The data services: the engine, the `EhDatabase` writer and the settings
/// around which the application's steps run.
///
/// Operations take `&self`; share a `Data` with an `Arc`. The database is
/// used one operation at a time.
pub struct Data {
    pub(crate) engine: Engine,
    database: Mutex<Writer>,
    settings: Settings,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) details: Mutex<SieveCache<i64, GalleryDetailPage>>,
    pub(crate) listed: Mutex<SieveCache<i64, GalleryItemSummary>>,
    pub(crate) statuses: broadcast::Sender<FavoriteStatus>,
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
            database: Mutex::new(database),
            settings: Settings::new(preferences),
            clock,
            details: Mutex::new(SieveCache::new(DETAIL_CACHE_SIZE)),
            listed: Mutex::new(SieveCache::new(LISTED_CACHE_SIZE)),
            statuses: broadcast::channel(STATUS_BACKLOG).0,
        }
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

    /// The database, for one synchronous operation; never held across an
    /// await.
    pub(crate) fn database(&self) -> MutexGuard<'_, Writer> {
        self.database.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The gallery site the settings select.
    pub(crate) fn site(&self) -> Result<GallerySite, Error> {
        self.settings.gallery_site()
    }
}
