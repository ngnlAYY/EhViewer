//! The services of the application built without `cfg(test)`, seen from
//! outside the crate.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use ehviewer::services::{Environment, Host, Identity, Package, Services};
use ehviewer_data::clock::Zone;
use ehviewer_http::{CookieJar, MemoryJar, Route, TrustStore};
use ehviewer_reader::decode::Device;
use ehviewer_screens::env::Env;
use ehviewer_storage::writer::{JournalMode, Platform};
use ehviewer_testing::closed_origin;

/// A platform with directories below one root and nobody signed in.
struct Scratch {
    environment: Environment,
    jar: Arc<MemoryJar>,
    asked_for_trust_store: AtomicBool,
}

impl Scratch {
    fn new(root: &Path, routes: Vec<Route>) -> Self {
        let files = root.join("files");
        Self {
            environment: Environment {
                downloads: files.join("download"),
                files,
                databases: root.join("databases"),
                cache: root.join("cache"),
                external_files: None,
                external_cache: None,
                chrome_version: "140.0.0.0".to_owned(),
                routes,
                database: Platform {
                    journal: JournalMode::WriteAheadLogging,
                    page_size: 4096,
                    locale: "en_US".to_owned(),
                },
                device: Device {
                    sdk: 0,
                    screen_width: 480,
                    screen_height: 800,
                },
                low_ram: false,
                app_max_memory: 0,
                total_memory: -1,
                package: Package {
                    name: "scratch".to_owned(),
                    version_name: "0".to_owned(),
                    version_code: 0,
                },
                device_info: String::new(),
            },
            jar: Arc::new(MemoryJar::new()),
            asked_for_trust_store: AtomicBool::new(false),
        }
    }
}

struct SignedOut;

impl Identity for SignedOut {
    fn has_signed_in(&self) -> bool {
        false
    }

    fn remove_all_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }

    fn flush(&self) {}
}

struct Utc;

impl Zone for Utc {
    fn offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

impl Host for Scratch {
    fn environment(&self) -> &Environment {
        &self.environment
    }

    fn cookies(&self) -> Arc<dyn CookieJar> {
        Arc::clone(&self.jar) as Arc<dyn CookieJar>
    }

    fn trust_store(&self) -> Option<Arc<dyn TrustStore>> {
        self.asked_for_trust_store.store(true, Ordering::Relaxed);
        None
    }

    fn identity(&self) -> Arc<dyn Identity> {
        Arc::new(SignedOut)
    }

    fn zone(&self) -> Arc<dyn Zone> {
        Arc::new(Utc)
    }
}

#[test]
fn the_startup_tasks_run_on_after_the_start_returns() {
    let root = tempfile::tempdir().unwrap();
    let origin = closed_origin();
    let routes = [
        "e-hentai.org",
        "api.e-hentai.org",
        "raw.githubusercontent.com",
    ]
    .map(|host| Route {
        host: host.to_owned(),
        origin: origin.clone(),
    });
    let host = Scratch::new(root.path(), routes.into());
    let services = Services::start(&host).unwrap();
    assert!(host.asked_for_trust_store.load(Ordering::Relaxed));
    let limit = Instant::now() + Duration::from_secs(10);
    while !Env::downloads(&services).initialized() {
        assert!(Instant::now() < limit, "the download list was not prepared");
        thread::sleep(Duration::from_millis(5));
    }
}
