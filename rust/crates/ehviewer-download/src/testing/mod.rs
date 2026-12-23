//! Fixtures of the unit tests: a temporary database, settings and download
//! location behind a library.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{Config, Registry, Services};
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use tempfile::TempDir;

use crate::item::Item;
use crate::library::Library;
use crate::location::HostLocation;
use crate::queue::{Manager, Pacing};

/// A library over temporary files.
pub(crate) struct Fixture {
    pub(crate) temp: TempDir,
    pub(crate) library: Arc<Library>,
}

impl Fixture {
    /// The root of the download directories.
    pub(crate) fn downloads(&self) -> PathBuf {
        self.temp.path().join("download")
    }

    /// Opens the library again over the same files.
    pub(crate) fn reopen(&mut self) {
        self.library = open(self.temp.path(), &[]);
    }
}

/// A database writer on a new file.
pub(crate) fn writer(path: &std::path::Path) -> Writer {
    if !path.exists() {
        std::fs::write(path, []).expect("database file");
    }
    let platform = Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    writer::open(path, Database::Eh, &platform).expect("database")
}

fn open(root: &std::path::Path, settings: &[(&str, Value)]) -> Arc<Library> {
    std::fs::create_dir_all(root.join("download")).expect("download root");
    let preferences = SharedPreferences::deferred(root.join("settings.preferences_pb"));
    preferences
        .commit(|next| {
            for (key, value) in settings {
                next.set((*key).to_owned(), value.clone());
            }
        })
        .expect("settings");
    Library::open(
        writer(&root.join("eh.db")),
        Arc::new(HostLocation::new(root.join("download"))),
        preferences,
        step_clock(),
    )
    .expect("library")
}

/// A clock that moves one second per reading.
fn step_clock() -> Arc<dyn Fn() -> i64 + Send + Sync> {
    let now = AtomicI64::new(1_700_000_000_000);
    Arc::new(move || now.fetch_add(1000, Ordering::SeqCst))
}

/// A library with `settings` stored.
pub(crate) fn fixture(settings: &[(&str, Value)]) -> Fixture {
    let temp = tempfile::tempdir().expect("temp dir");
    let library = open(temp.path(), settings);
    Fixture { temp, library }
}

/// A listed gallery.
pub(crate) fn summary(gallery_id: i64, title: &str) -> GalleryItemSummary {
    GalleryItemSummary {
        title: title.to_owned(),
        tags: vec!["female:glasses".to_owned()],
        page_count: 3,
        language: Some("english".to_owned()),
        ..GalleryItemSummary::sample(gallery_id)
    }
}

/// A download manager over `fixture`, with the services its spiders use.
pub(crate) fn manager(fixture: &Fixture) -> (Arc<Manager>, Services) {
    let engine = Engine::new(
        HttpConfig::new("141.0.7390.122"),
        Arc::new(MemoryJar::new()),
    )
    .unwrap();
    let services = Services {
        engine: engine.clone(),
        downloads: fixture.library.clone(),
        image_cache: Arc::new(DiskCache::images(fixture.temp.path().join("images"), 64).unwrap()),
        info_cache: Arc::new(DiskCache::info(fixture.temp.path().join("info")).unwrap()),
    };
    let registry = Arc::new(Registry::new(
        services.clone(),
        Config::new(GallerySite::Public).fixed(),
    ));
    let manager = Manager::new(
        fixture.library.clone(),
        registry,
        engine,
        Arc::new(|| GallerySite::Public),
        Pacing::default(),
    )
    .unwrap();
    (manager, services)
}

/// Stores a download of `gallery_id` and adds it to the list.
pub(crate) fn add(library: &Library, gallery_id: i64, title: &str, time: i64) -> Item {
    let gallery = summary(gallery_id, title);
    let dirname = library.dirname(&gallery).expect("dirname");
    let item = Item::new(&gallery, dirname, None, time);
    library.persist(&item).expect("persist");
    library.insert(item.clone()).expect("insert");
    item
}
