//! The data services under test and the fixtures they read.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use ehviewer_data::Data;
use ehviewer_data::clock::Clock;
use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar, Route};
use ehviewer_net::gallery::list;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_storage::inspection::{self, ReadOnlyCopy};
use ehviewer_storage::writer::{self, JournalMode, Platform};

use crate::server::{Recorded, Reply, Server};

/// 2023-11-14 22:13:20 UTC, UTC day 19675.
pub const NOW_MILLIS: i64 = 1_700_000_000_000;
/// The UTC day of [`NOW_MILLIS`].
pub const TODAY: i32 = 19_675;

const HOSTS: [&str; 5] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
];

/// A clock that stands still until a test moves it; local time is UTC+8.
pub struct TestClock {
    millis: AtomicI64,
}

impl TestClock {
    pub fn set(&self, millis: i64) {
        self.millis.store(millis, Ordering::Relaxed);
    }
}

impl Clock for TestClock {
    fn now_millis(&self) -> i64 {
        self.millis.load(Ordering::Relaxed)
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        8 * 3600
    }
}

/// Data services over a temporary database and settings file, an engine whose
/// site hosts are served by a loopback server, and a test clock.
pub struct Harness {
    pub data: Data,
    pub server: Server,
    pub clock: Arc<TestClock>,
    pub database: PathBuf,
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn directory() -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-data-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("directory");
    directory
}

/// A fixture of `ehviewer-net`.
pub fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ehviewer-net/test_data")
        .join(name);
    std::fs::read_to_string(path).expect("fixture")
}

/// The pages of the site: the fixtures by path.
pub fn site(request: &Recorded) -> Reply {
    match request.path() {
        "/api.php" => Reply::ok(fixture("gallery_metadata.json")),
        "/news.php" => Reply::ok(fixture("news.html")),
        "/favorites.php" => Reply::ok(fixture("gallery_favorites.html")),
        "/gallerypopups.php" => Reply::ok("<html></html>"),
        path if path.starts_with("/g/") => Reply::ok(fixture("gallery_detail.html")),
        _ => Reply::ok(fixture("gallery_list.html")),
    }
}

impl Harness {
    /// The site answers as [`site`] does.
    pub async fn start() -> Self {
        Self::with(&[], site).await
    }

    /// The site answers with `handler`; `settings` are stored first.
    pub async fn with(
        settings: &[(&str, Value)],
        handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static,
    ) -> Self {
        Self::build(settings, handler, false).await
    }

    /// The site hosts are routed to a port nothing listens on.
    pub async fn offline() -> Self {
        Self::build(&[], site, true).await
    }

    async fn build(
        settings: &[(&str, Value)],
        handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static,
        offline: bool,
    ) -> Self {
        let directory = directory();
        let database = directory.join("eh.db");
        std::fs::write(&database, []).expect("database file");
        let platform = Platform {
            journal: JournalMode::WriteAheadLogging,
            page_size: 4096,
            locale: "en_US".to_owned(),
        };
        let writer = writer::open(&database, Database::Eh, &platform).expect("database");
        let preferences = directory.join("settings.preferences_pb");
        let mut file = PreferencesFile::new(&preferences);
        let current = file.read().expect("settings");
        let mut next = current.clone();
        for (key, value) in settings {
            next.set((*key).to_owned(), value.clone());
        }
        file.update(&current, &next).expect("settings");
        let server = Server::start(handler).await;
        let mut config = Config::new("141.0.7390.122");
        config.routes = HOSTS
            .iter()
            .map(|host| Route {
                host: (*host).to_owned(),
                origin: if offline {
                    "http://127.0.0.1:1".to_owned()
                } else {
                    server.origin()
                },
            })
            .collect();
        let engine = Engine::new(config, Arc::new(MemoryJar::new())).expect("engine");
        let clock = Arc::new(TestClock {
            millis: AtomicI64::new(NOW_MILLIS),
        });
        let data = Data::new(
            engine,
            writer,
            PreferencesFile::new(&preferences),
            clock.clone(),
        );
        Self {
            data,
            server,
            clock,
            database,
        }
    }

    /// A reader of the database file as the data services left it.
    pub fn store(&self) -> ReadOnlyCopy {
        inspection::open(&self.database, Database::Eh).expect("store")
    }
}

/// The galleries of the list fixture: a rated, favorited one with tags and a
/// plain one.
pub fn listed() -> Vec<GalleryItemSummary> {
    list::parse(&fixture("gallery_list.html"))
        .expect("list")
        .items
}

/// The list fixture without its rated mark.
pub fn unrated_list() -> String {
    fixture("gallery_list.html").replace("ir irr", "ir")
}

/// The site's list URL as the application builds it.
pub const LIST_URL: &str = "https://e-hentai.org/";
/// The site's favorites URL.
pub const FAVORITES_URL: &str = "https://e-hentai.org/favorites.php";
/// The detail URL of the detail fixture.
pub const DETAIL_URL: &str = "https://e-hentai.org/g/42/0123456789/";
