//! What the tests of the application add to `ehviewer-testing`: the hosts the
//! application talks to, an engine over them and services in a scratch
//! directory.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_data::clock::Zone;
use ehviewer_download::Location;
use ehviewer_effects::event::Sink;
use ehviewer_effects::port::Effects;
use ehviewer_effects::recorder::Recorder;
use ehviewer_engine::Engine;
use ehviewer_http::{Config, CookieJar, MemoryJar, Route, TrustStore};
use ehviewer_locks::Locked;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::WebPages;
use ehviewer_storage::downloads::{Download, DownloadInfo};
use ehviewer_storage::library::Gallery;
pub use ehviewer_testing::{Reply, Server, closed_origin};
use ehviewer_updater::Endpoint;

use crate::services::tags::Source;
use crate::services::{
    DailyScheduler, Desktop, Environment, Error, EventNotices, Host, Identity, Layout, Locations,
    Services, SystemLog, TagDatabase, Target,
};

/// The event panes posted as notifications, in order.
#[derive(Default)]
pub struct Posted(pub Mutex<Vec<String>>);

impl EventNotices for Posted {
    fn post(&self, html: &str) {
        self.0.locked().push(html.to_owned());
    }
}

pub const HOSTS: [&str; 6] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
    "raw.githubusercontent.com",
];

impl Services {
    /// Blocks until the startup tasks have ended; they end by themselves.
    ///
    /// # Panics
    /// When called from a thread that runs a task of an async runtime.
    pub(crate) fn wait_for_background(&self) {
        let task = self.background.locked().take();
        if let (Some(task), Some(runtime)) = (task, &self.runtime) {
            let _ = runtime.block_on(task);
        }
    }
}

pub fn routes(origin: &str) -> Vec<Route> {
    HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: origin.to_owned(),
        })
        .collect()
}

pub fn engine(origin: &str) -> Engine {
    let mut config = Config::new("140.0.0.0");
    config.routes = routes(origin);
    Engine::new(config, Arc::new(MemoryJar::new())).expect("engine")
}

pub fn desktop(root: &Path, origin: &str) -> Desktop {
    Desktop::new(root).with_routes(routes(origin))
}

/// Services whose hosts are served by `origin`, and whose startup tasks have
/// ended.
pub fn start_at(root: &Path, origin: &str) -> Result<Services, Error> {
    let services = Services::start(&desktop(root, origin))?;
    services.wait_for_background();
    Ok(services)
}

/// [`start_at`] over a database that already lists `downloads`. A download with
/// a `dirname` has a page file in that directory.
pub fn start_listing(root: &Path, origin: &str, downloads: &[DownloadInfo]) -> Services {
    drop(start_at(root, origin).expect("services"));
    let environment = Desktop::new(root).environment().clone();
    let mut writer = ehviewer_storage::writer::open(
        &layout(root).database,
        ehviewer_database::schema::Database::Eh,
        &environment.database,
    )
    .expect("database");
    for info in downloads {
        ehviewer_storage::downloads::put_download_info_keeping_favorite(&mut writer, info)
            .expect("download");
        if let Some(dirname) = &info.dirname {
            let name = ehviewer_storage::downloads::Dirname {
                gid: info.download.gid,
                dirname: dirname.clone(),
            };
            ehviewer_storage::downloads::put_dirname(&mut writer, &name).expect("directory name");
            let directory = environment.downloads.join(dirname);
            fs::create_dir_all(&directory).expect("directory");
            fs::write(directory.join("00000001.jpg"), b"page").expect("page");
        }
    }
    drop(writer);
    start_at(root, origin).expect("services")
}

/// Services whose hosts are a loopback port nobody listens on, and whose
/// startup tasks have ended.
pub fn start(root: &Path) -> Result<Services, Error> {
    start_at(root, &closed_origin())
}

/// A published tag dataset with the name of a namespace and one female tag.
pub const TAG_DATASET: &str = r#"{"data":[{"namespace":"rows","data":{"female":{"name":"F"}}},{"namespace":"female","data":{"aa":{"name":"hint"}}}]}"#;

/// The tag dictionary kept in `directory` and published by `origin` at `/sha`
/// and `/data`.
pub fn tag_database(origin: &str, directory: impl Into<PathBuf>) -> Arc<TagDatabase> {
    Arc::new(TagDatabase::new(
        directory,
        Source {
            checksum_file: "tags.sha1".to_owned(),
            checksum_url: format!("{origin}/sha"),
            data_file: "tags.json".to_owned(),
            data_url: format!("{origin}/data"),
            max_bytes: 1024,
            idle_limit: Duration::from_secs(10),
        },
    ))
}

/// The desktop platform with what a test puts in place of its parts; a part
/// that is unset is the desktop's.
pub struct TestHost {
    pub desktop: Desktop,
    /// The effects are a [`Recorder`], kept in `recorder`.
    pub record_effects: bool,
    pub recorder: Mutex<Option<Arc<Recorder>>>,
    pub web_pages: Option<Arc<dyn WebPages>>,
    pub scheduler: Option<Arc<dyn DailyScheduler>>,
    pub locations: Option<Arc<dyn Locations>>,
    pub system_log: Option<Arc<dyn SystemLog>>,
    /// The API that publishes the releases.
    pub update_api: Option<String>,
    pub trust_store: Option<Arc<dyn TrustStore>>,
}

impl TestHost {
    pub fn new(desktop: Desktop) -> Self {
        Self {
            desktop,
            record_effects: false,
            recorder: Mutex::default(),
            web_pages: None,
            scheduler: None,
            locations: None,
            system_log: None,
            update_api: None,
            trust_store: None,
        }
    }
}

impl Host for TestHost {
    fn environment(&self) -> &Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn CookieJar> {
        self.desktop.cookies()
    }

    fn trust_store(&self) -> Option<Arc<dyn TrustStore>> {
        self.trust_store.clone()
    }

    fn identity(&self) -> Arc<dyn Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn Zone> {
        self.desktop.zone()
    }

    fn download_location(&self, target: &Target) -> io::Result<Arc<dyn Location>> {
        self.desktop.download_location(target)
    }

    fn update_endpoint(&self) -> Endpoint {
        self.update_api
            .as_deref()
            .map_or_else(|| self.desktop.update_endpoint(), Endpoint::at)
    }

    fn daily_scheduler(&self) -> Option<Arc<dyn DailyScheduler>> {
        self.scheduler
            .clone()
            .or_else(|| self.desktop.daily_scheduler())
    }

    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        self.web_pages.clone().or_else(|| self.desktop.web_pages())
    }

    fn locations(&self) -> Arc<dyn Locations> {
        self.locations
            .clone()
            .unwrap_or_else(|| self.desktop.locations())
    }

    fn system_log(&self) -> Option<Arc<dyn SystemLog>> {
        self.system_log
            .clone()
            .or_else(|| self.desktop.system_log())
    }

    fn effects(&self, sink: Sink) -> Arc<dyn Effects> {
        if !self.record_effects {
            return self.desktop.effects(sink);
        }
        let recorder = Arc::new(Recorder::new(sink));
        *self.recorder.locked() = Some(Arc::clone(&recorder));
        recorder
    }
}

pub fn layout(root: &Path) -> Layout {
    Layout::of(Desktop::new(root).environment())
}

/// Writes `entries` into the settings file below `root` before a start.
pub fn store(root: &Path, entries: &[(&str, Value)]) {
    let path = layout(root).settings;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    SharedPreferences::deferred(path)
        .commit(|next| {
            for (key, value) in entries {
                next.set((*key).to_owned(), value.clone());
            }
        })
        .unwrap();
}

pub fn download(gid: i64, state: i32) -> DownloadInfo {
    DownloadInfo {
        gallery: Gallery {
            gid,
            token: "0123456789".to_owned(),
            title: Some(format!("gallery {gid}")),
            title_jpn: None,
            thumb_key: None,
            category: 2,
            posted: None,
            uploader: None,
            rating: 4.5,
            simple_tags: None,
            pages: 12,
            simple_language: None,
            favorite_slot: -2,
        },
        dirname: None,
        artists: Vec::new(),
        download: Download {
            gid,
            state,
            legacy: 0,
            time: 1_700_000_000_000,
            label: None,
        },
    }
}
