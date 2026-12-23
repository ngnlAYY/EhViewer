//! A download manager wired to a fake site, a temporary database and a short
//! clock.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_download::{Event, HostLocation, Item, Library, Location, Manager, Pacing};
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar, Route};
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{Config, Registry, Services, Timing};
use ehviewer_storage::downloads::{self, DownloadInfo};
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use ehviewer_testing::site::{HOSTS, Site, TOKEN};
use ehviewer_testing::{Server, until};
use tempfile::TempDir;
use tokio::sync::mpsc::UnboundedReceiver;

pub struct Rig {
    pub server: Server,
    pub temp: TempDir,
    pub library: Arc<Library>,
    pub registry: Arc<Registry>,
    pub manager: Arc<Manager>,
}

pub fn gallery(gallery_id: i64, pages: i32) -> GalleryItemSummary {
    GalleryItemSummary {
        token: TOKEN.to_owned(),
        tags: vec!["female:glasses".to_owned()],
        page_count: pages,
        language: Some("english".to_owned()),
        ..GalleryItemSummary::sample(gallery_id)
    }
}

fn platform() -> Platform {
    Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    }
}

pub fn database(path: &std::path::Path) -> Writer {
    if !path.exists() {
        std::fs::write(path, []).expect("database file");
    }
    writer::open(path, Database::Eh, &platform()).expect("database")
}

pub fn pacing() -> Pacing {
    Pacing {
        speed_window: Duration::from_millis(200),
        speed_sample: Duration::from_millis(40),
    }
}

impl Rig {
    pub async fn new(site: &Site) -> Self {
        Self::with(site, &[]).await
    }

    /// A rig whose settings hold `settings` besides a zero request delay.
    pub async fn with(site: &Site, settings: &[(&str, Value)]) -> Self {
        Self::tuned(site, settings, |_| {}).await
    }

    /// A rig as [`Rig::with`] whose spider configuration `tune` adjusts.
    pub async fn tuned(
        site: &Site,
        settings: &[(&str, Value)],
        tune: impl FnOnce(&mut Config),
    ) -> Self {
        Self::build(site, settings, tune, |host| Arc::new(host)).await
    }

    /// A rig as [`Rig::with`] whose downloads are under the location that
    /// `locate` makes of the host one.
    pub async fn located(
        site: &Site,
        settings: &[(&str, Value)],
        locate: impl FnOnce(HostLocation) -> Arc<dyn Location>,
    ) -> Self {
        Self::build(site, settings, |_| {}, locate).await
    }

    async fn build(
        site: &Site,
        settings: &[(&str, Value)],
        tune: impl FnOnce(&mut Config),
        locate: impl FnOnce(HostLocation) -> Arc<dyn Location>,
    ) -> Self {
        let server = Server::start(site.handler()).await;
        let temp = tempfile::tempdir().expect("temp dir");
        let preferences = SharedPreferences::deferred(temp.path().join("settings.preferences_pb"));
        preferences
            .commit(|next| {
                next.set("download_delay_3".to_owned(), Value::Integer(0));
                for (key, value) in settings {
                    next.set((*key).to_owned(), value.clone());
                }
            })
            .expect("settings");
        std::fs::create_dir_all(temp.path().join("download")).expect("download root");
        let library = Library::open(
            database(&temp.path().join("eh.db")),
            locate(HostLocation::new(temp.path().join("download"))),
            preferences,
            Arc::new({
                let now = AtomicI64::new(1_700_000_000_000);
                move || now.fetch_add(1000, Ordering::SeqCst)
            }),
        )
        .expect("library");
        let mut http = HttpConfig::new("141.0.7390.122");
        http.routes = HOSTS
            .iter()
            .map(|host| Route {
                host: (*host).to_owned(),
                origin: server.origin(),
            })
            .collect();
        let engine = Engine::new(http, Arc::new(MemoryJar::new())).expect("engine");
        let services = Services {
            engine: engine.clone(),
            downloads: library.clone(),
            image_cache: Arc::new(
                DiskCache::images(temp.path().join("images"), 64).expect("image cache"),
            ),
            info_cache: Arc::new(DiskCache::info(temp.path().join("info")).expect("info cache")),
        };
        let mut config = library
            .settings()
            .expect("settings")
            .spider_config(GallerySite::Public, &Config::new(GallerySite::Public));
        config.timing = Timing {
            connect: Duration::from_secs(5),
            speed_window: Duration::from_millis(200),
            speed_sample: Duration::from_millis(50),
        };
        tune(&mut config);
        let registry = Arc::new(Registry::new(services, config.fixed()));
        let manager = Manager::new(
            library.clone(),
            registry.clone(),
            engine,
            Arc::new(|| GallerySite::Public),
            pacing(),
        )
        .expect("manager");
        Self {
            server,
            temp,
            library,
            registry,
            manager,
        }
    }

    /// The download directory of a gallery called `Title`.
    pub fn dir(&self, gallery_id: i64) -> PathBuf {
        self.temp
            .path()
            .join("download")
            .join(format!("{gallery_id}-Title"))
    }

    /// The rows the database holds, read through a second connection.
    pub fn stored(&self) -> Vec<DownloadInfo> {
        downloads::download_infos(&database(&self.temp.path().join("eh.db"))).expect("rows")
    }

    /// Waits until nothing runs, nothing waits and no stopped download still
    /// writes its files.
    pub async fn idle(&self) {
        let wait = async {
            while !self.manager.is_idle() || self.manager.is_stopping() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), wait)
            .await
            .expect("the manager becomes idle");
    }
}

/// Waits until the download of `gallery_id` ends and returns it.
pub async fn ended(events: &mut UnboundedReceiver<Event>, gallery_id: i64) -> Item {
    until(events, |event| match event {
        Event::Finished(item) if item.gid() == gallery_id => Some(Item::clone(item)),
        _ => None,
    })
    .await
}

/// The listener events up to and including the end of `gallery_id`, as short
/// names.
pub async fn story(events: &mut UnboundedReceiver<Event>, gallery_id: i64) -> Vec<String> {
    let mut story = Vec::new();
    until(events, |event| {
        let (name, gid) = match event {
            Event::Fatal(_) => ("fatal", 0),
            Event::Started(item) => ("started", item.gid()),
            Event::Progress(item) => ("progress", item.gid()),
            Event::Finished(item) => ("finished", item.gid()),
            Event::Cancelled(item) => ("cancelled", item.gid()),
            Event::Changed(_) | Event::Removed(_) => return None,
        };
        story.push(format!("{name}:{gid}"));
        (name == "finished" && gid == gallery_id).then_some(())
    })
    .await;
    story.dedup();
    story
}
