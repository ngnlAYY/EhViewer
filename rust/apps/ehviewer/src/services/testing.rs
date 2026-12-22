//! What the tests of the application add to `ehviewer-testing`: the hosts the
//! application talks to, an engine over them and services in a scratch
//! directory.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar, Route};
use ehviewer_locks::Locked;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_storage::downloads::{Download, DownloadInfo};
use ehviewer_storage::library::Gallery;
pub use ehviewer_testing::{Reply, Server, closed_origin};

use crate::services::{Desktop, Error, EventNotices, Host, Layout, Services};

/// The event panes posted as notifications, in order.
#[derive(Default)]
pub struct Posted(pub Mutex<Vec<String>>);

impl EventNotices for Posted {
    fn post(&self, html: &str) {
        self.0.locked().push(html.to_owned());
    }
}

/// The hosts the application talks to.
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

/// Routes of every host to `origin`.
pub fn routes(origin: &str) -> Vec<Route> {
    HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: origin.to_owned(),
        })
        .collect()
}

/// An engine whose hosts are served by `origin`.
pub fn engine(origin: &str) -> Engine {
    let mut config = Config::new("140.0.0.0");
    config.routes = routes(origin);
    Engine::new(config, Arc::new(MemoryJar::new())).expect("engine")
}

/// The desktop platform whose hosts are served by `origin`.
pub fn desktop(root: &Path, origin: &str) -> Desktop {
    Desktop::new(root).with_routes(routes(origin))
}

/// Services whose hosts are a loopback port nobody listens on, and whose
/// startup tasks have ended.
pub fn start(root: &Path) -> Result<Services, Error> {
    let services = Services::start(&desktop(root, &closed_origin()))?;
    services.wait_for_background();
    Ok(services)
}

/// The paths of the services below `root`.
pub fn layout(root: &Path) -> Layout {
    Layout::of(Desktop::new(root).environment())
}

/// Writes `entries` into the settings file below `root` before a start.
pub fn store(root: &Path, entries: &[(&str, Value)]) {
    let path = layout(root).settings;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = PreferencesFile::new(path);
    let current = file.read().unwrap();
    let mut next: Preferences = current.clone();
    for (key, value) in entries {
        next.set((*key).to_owned(), value.clone());
    }
    file.update(&current, &next).unwrap();
}

/// A download row of the gallery `gid` in the state `state`.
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
