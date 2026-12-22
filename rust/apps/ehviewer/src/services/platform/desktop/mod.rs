//! The platform of the crate's tests: directories below one root, an
//! in-memory cookie jar, local time equal to UTC and no platform effects.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use ehviewer_data::clock::Zone;
use ehviewer_http::{CookieJar, MemoryJar, Route};
use ehviewer_net::cookie::store::site_cookies;
use ehviewer_reader::decode::Device;
use ehviewer_storage::writer::{JournalMode, Platform};
use url::Url;

// The attribute tells the coverage gate that this is test code.
#[cfg(test)]
mod memory;

use crate::services::layout::APPLICATION_ID;
use crate::services::{Environment, Host, Identity, Package};

/// The Chrome version the `User-Agent` carries on the host.
const CHROME_VERSION: &str = "140.0.0.0";
/// The page size of the host's database files.
const PAGE_SIZE: i64 = 4096;
/// The screen the platform reports, in pixels.
const SCREEN: (u32, u32) = (480, 800);

/// The account of the in-memory cookie store.
struct JarIdentity(Arc<MemoryJar>);

impl Identity for JarIdentity {
    fn has_signed_in(&self) -> bool {
        let site: Url = "https://e-hentai.org/".parse().expect("a constant URL");
        site_cookies(self.0.stored(&site).as_deref()).signed_in
    }

    fn remove_all_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async { self.0.clear() })
    }

    fn flush(&self) {}
}

/// The time zone of the platform.
struct Utc;

impl Zone for Utc {
    fn offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

/// The platform of the crate's tests.
pub struct Desktop {
    environment: Environment,
    jar: Arc<MemoryJar>,
}

impl Desktop {
    /// The platform under `root`: `files`, `databases` and `cache` below it,
    /// downloads in `files/download`, and `shared/files` and `shared/cache` in
    /// the place of the application's directories on shared storage. Nothing
    /// is created yet.
    #[must_use]
    pub fn new(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        let files = root.join("files");
        Self {
            environment: Environment {
                downloads: files.join("download"),
                files,
                databases: root.join("databases"),
                cache: root.join("cache"),
                external_files: Some(root.join("shared").join("files")),
                external_cache: Some(root.join("shared").join("cache")),
                chrome_version: CHROME_VERSION.to_owned(),
                routes: Vec::new(),
                database: Platform {
                    journal: JournalMode::WriteAheadLogging,
                    page_size: PAGE_SIZE,
                    locale: "en_US".to_owned(),
                },
                device: Device {
                    sdk: 0,
                    screen_width: SCREEN.0,
                    screen_height: SCREEN.1,
                },
                low_ram: false,
                app_max_memory: 0,
                total_memory: memory::total_bytes(),
                package: Package {
                    name: APPLICATION_ID.to_owned(),
                    version_name: env!("CARGO_PKG_VERSION").to_owned(),
                    version_code: 0,
                },
                device_info: format!(
                    "OS={}\nARCH={}\nFAMILY={}",
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    std::env::consts::FAMILY
                ),
            },
            jar: Arc::new(MemoryJar::new()),
        }
    }

    /// The platform with requests to the hosts of `routes` sent to another
    /// origin.
    #[must_use]
    pub fn with_routes(mut self, routes: Vec<Route>) -> Self {
        self.environment.routes = routes;
        self
    }
}

impl Host for Desktop {
    fn environment(&self) -> &Environment {
        &self.environment
    }

    fn cookies(&self) -> Arc<dyn CookieJar> {
        Arc::clone(&self.jar) as Arc<dyn CookieJar>
    }

    fn identity(&self) -> Arc<dyn Identity> {
        Arc::new(JarIdentity(Arc::clone(&self.jar)))
    }

    fn zone(&self) -> Arc<dyn Zone> {
        Arc::new(Utc)
    }
}

#[cfg(test)]
mod tests;
