//! A queen wired to a fake site, temporary directories and a short clock.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar, Route};
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::storage::{DiskCache, HostDownloads};
use ehviewer_spider::{Config, Event, Gallery, Queen, Registry, Services, Timing};
use tempfile::TempDir;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::server::{Recorded, Reply, Server};
use crate::site::{GID, Site, TOKEN};

pub const HOSTS: [&str; 6] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
    "img.test",
];

pub struct Rig {
    pub server: Server,
    pub temp: TempDir,
    pub downloads: Arc<HostDownloads>,
    pub image_cache: Arc<DiskCache>,
    pub info_cache: Arc<DiskCache>,
    pub engine: Engine,
    pub config: Config,
}

pub fn summary(pages: i32) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id: GID,
        title: "Title".to_owned(),
        token: TOKEN.to_owned(),
        title_japanese: None,
        thumbnail_key: String::new(),
        category: 0,
        posted: String::new(),
        uploader: None,
        disowned: false,
        rating: 4.5,
        rated: false,
        tags: vec!["female:glasses".to_owned()],
        page_count: pages,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language: Some("english".to_owned()),
        favorite_slot: -2,
        favorite_name: None,
        favorite_note: None,
    }
}

pub fn gallery(pages: i32) -> Gallery {
    Gallery {
        summary: summary(pages),
        tag_groups: None,
    }
}

pub fn config() -> Config {
    let mut config = Config::new(GallerySite::Public);
    config.delay = Duration::ZERO;
    config.timing = Timing {
        connect: Duration::from_secs(5),
        speed_window: Duration::from_millis(200),
        speed_sample: Duration::from_millis(50),
    };
    config
}

impl Rig {
    pub async fn new(site: &Site) -> Self {
        Self::serving(site.handler()).await
    }

    pub async fn serving(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let server = Server::start(handler).await;
        let mut http = HttpConfig::new("141.0.7390.122");
        http.routes = HOSTS
            .iter()
            .map(|host| Route {
                host: (*host).to_owned(),
                origin: server.origin(),
            })
            .collect();
        let temp = tempfile::tempdir().expect("temp dir");
        let downloads = Arc::new(HostDownloads::new(temp.path().join("download")));
        std::fs::create_dir_all(temp.path().join("download")).expect("download root");
        Self {
            engine: Engine::new(http, Arc::new(MemoryJar::new())).expect("engine"),
            image_cache: Arc::new(
                DiskCache::images(temp.path().join("images"), 640).expect("image cache"),
            ),
            info_cache: Arc::new(DiskCache::info(temp.path().join("info")).expect("info cache")),
            downloads,
            server,
            temp,
            config: config(),
        }
    }

    pub fn services(&self) -> Services {
        Services {
            engine: self.engine.clone(),
            downloads: self.downloads.clone(),
            image_cache: self.image_cache.clone(),
            info_cache: self.info_cache.clone(),
        }
    }

    pub fn queen(&self, gallery: Gallery) -> Arc<Queen> {
        Queen::new(self.services(), self.config.clone().fixed(), gallery)
    }

    pub fn registry(&self) -> Registry {
        Registry::new(self.services(), self.config.clone().fixed())
    }

    /// The download directory of the test gallery.
    pub fn directory(&self) -> PathBuf {
        self.temp
            .path()
            .join("download")
            .join(format!("{GID}-Title"))
    }
}

/// Waits for the first event `matching` accepts, panicking after a timeout.
pub async fn until<T>(
    events: &mut UnboundedReceiver<Event>,
    mut matching: impl FnMut(&Event) -> Option<T>,
) -> T {
    let wait = async {
        while let Some(event) = events.recv().await {
            if let Some(found) = matching(&event) {
                return found;
            }
        }
        panic!("the event channel closed");
    };
    tokio::time::timeout(Duration::from_secs(20), wait)
        .await
        .expect("the expected event arrives")
}

/// Waits for the completion of the gallery.
pub async fn finished(events: &mut UnboundedReceiver<Event>) -> (usize, usize, bool) {
    until(events, |event| match event {
        Event::Finished {
            finished,
            downloaded,
            failed,
            ..
        } => Some((*finished, *downloaded, *failed)),
        _ => None,
    })
    .await
}

/// Waits until page `index` is announced as stored.
pub async fn ready(events: &mut UnboundedReceiver<Event>, index: usize) {
    until(events, |event| match event {
        Event::PageReady { index: ready } if *ready == index => Some(()),
        _ => None,
    })
    .await;
}

/// Waits for the failure of page `index` and returns its message.
pub async fn failure(events: &mut UnboundedReceiver<Event>, index: usize) -> Option<String> {
    until(events, |event| match event {
        Event::PageFailure {
            index: failed,
            error,
            ..
        } if *failed == index => Some(error.as_ref().map(ToString::to_string)),
        _ => None,
    })
    .await
}
