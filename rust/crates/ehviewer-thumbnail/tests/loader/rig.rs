//! A loader over a loopback server, a temp cache and fake download directories.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar, Route};
use ehviewer_reader::decode::Device;
use ehviewer_spider::storage::{DiskCache, HostDirectory};
use ehviewer_spider::{BlobCache, Directory};
use ehviewer_thumbnail::downloaded::Galleries;
use ehviewer_thumbnail::loader::{Config, Services, Thumbnails};
use ehviewer_thumbnail::memory::MemoryBudget;
use tempfile::TempDir;

use crate::server::{Reply, Server};

/// The hosts the loopback server answers for.
pub const HOSTS: [&str; 4] = [
    "ehgt.org",
    "s.exhentai.org",
    "x.hath.network",
    "avatar.test",
];

/// The bytes of a fixture of the reader.
pub fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_data/reader")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The download directories of the test: one folder per name below `root`.
pub struct Fake {
    pub root: PathBuf,
    pub recorded: Mutex<Vec<(i64, String)>>,
    pub missing: AtomicBool,
    pub unreadable: AtomicBool,
    pub unstorable: AtomicBool,
}

impl Galleries for Fake {
    fn directory(&self, dirname: &str) -> io::Result<Option<Arc<dyn Directory>>> {
        if self.unreadable.load(Ordering::SeqCst) {
            return Err(io::Error::other("no such location"));
        }
        let path = self.root.join(dirname);
        Ok((!self.missing.load(Ordering::SeqCst) && path.is_dir())
            .then(|| Arc::new(HostDirectory::new(path)) as Arc<dyn Directory>))
    }

    fn record_thumb_key(&self, gid: i64, key: &str) -> io::Result<()> {
        if self.unstorable.load(Ordering::SeqCst) {
            return Err(io::Error::other("database is locked"));
        }
        self.recorded.lock().unwrap().push((gid, key.to_owned()));
        Ok(())
    }
}

pub struct Rig {
    pub thumbnails: Thumbnails,
    pub server: Server,
    pub fake: Arc<Fake>,
    pub cache: Arc<DiskCache>,
    /// Keeps the directories alive.
    _temp: TempDir,
}

pub fn device(sdk: u32) -> Device {
    Device {
        sdk,
        screen_width: 1080,
        screen_height: 2400,
    }
}

impl Rig {
    /// A rig on API 34 answering with `handler`.
    pub async fn new(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Self {
        Self::with(34, handler, |_| {}).await
    }

    /// A rig on API `sdk`; `tweak` changes the loader's configuration.
    pub async fn with(
        sdk: u32,
        handler: impl Fn(&str) -> Reply + Send + Sync + 'static,
        tweak: impl FnOnce(&mut Config),
    ) -> Self {
        let server = Server::start(handler).await;
        let temp = tempfile::tempdir().unwrap();
        let cache = Arc::new(DiskCache::new(temp.path().join("thumb"), 80 << 20).unwrap());
        std::fs::create_dir_all(temp.path().join("download")).unwrap();
        let fake = Arc::new(Fake {
            root: temp.path().join("download"),
            recorded: Mutex::new(Vec::new()),
            missing: AtomicBool::new(false),
            unreadable: AtomicBool::new(false),
            unstorable: AtomicBool::new(false),
        });
        let mut http = HttpConfig::new("141.0.7390.122");
        http.routes = HOSTS
            .iter()
            .map(|host| Route {
                host: (*host).to_owned(),
                origin: server.origin(),
            })
            .collect();
        let mut config = Config::new(device(sdk), MemoryBudget { bytes: 8 << 20 });
        config.request_timeout = Some(Duration::from_secs(5));
        tweak(&mut config);
        let thumbnails = Thumbnails::new(
            config,
            Services {
                engine: Engine::new(http, Arc::new(MemoryJar::new())).unwrap(),
                cache: Arc::clone(&cache) as Arc<dyn BlobCache>,
                galleries: Arc::clone(&fake) as Arc<dyn Galleries>,
                platform: None,
            },
        );
        Self {
            thumbnails,
            server,
            fake,
            cache,
            _temp: temp,
        }
    }

    /// A loader over the rig's server and download directories whose disk cache
    /// is `cache`.
    pub fn loader_over(&self, cache: Arc<dyn BlobCache>) -> Thumbnails {
        let mut http = HttpConfig::new("141.0.7390.122");
        http.routes = HOSTS
            .iter()
            .map(|host| Route {
                host: (*host).to_owned(),
                origin: self.server.origin(),
            })
            .collect();
        Thumbnails::new(
            Config::new(device(34), MemoryBudget { bytes: 8 << 20 }),
            Services {
                engine: Engine::new(http, Arc::new(MemoryJar::new())).unwrap(),
                cache,
                galleries: Arc::clone(&self.fake) as Arc<dyn Galleries>,
                platform: None,
            },
        )
    }

    /// The folder of a download directory, created.
    pub fn download_directory(&self, name: &str) -> PathBuf {
        let path = self.fake.root.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    }
}
