//! The host application's platform: a per-user data directory and an
//! in-memory cookie jar.

use std::ffi::OsString;
use std::fs;
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use ehviewer_data::clock::Zone;
use ehviewer_download::{HostLocation, Location};
use ehviewer_http::{CookieJar, MemoryJar, Route};
use ehviewer_net::cookie::store::site_cookies;
use ehviewer_reader::decode::Device;
use ehviewer_storage::writer::{JournalMode, Platform};
use url::Url;

mod memory;

use super::Error;
use super::layout::APPLICATION_ID;
use super::location::Target;
use super::zone::SystemZone;
use super::{Environment, Host, Identity, Package};

/// The Chrome version the `User-Agent` carries on the host.
const CHROME_VERSION: &str = "140.0.0.0";
/// The page size of the host's database files.
const PAGE_SIZE: i64 = 4096;
/// The window the desktop binary opens.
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

/// The platform of the desktop binary.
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

    /// The platform in the user's data directory: `$XDG_DATA_HOME`, else
    /// `$HOME/.local/share`, then the application id.
    ///
    /// # Errors
    /// [`Error::UserData`] when neither variable names a directory.
    pub fn per_user() -> Result<Self, Error> {
        Self::in_user_data(|name| std::env::var_os(name))
    }

    fn in_user_data(variable: impl Fn(&str) -> Option<OsString>) -> Result<Self, Error> {
        let absolute = |name: &str| {
            variable(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let data = absolute("XDG_DATA_HOME")
            .or_else(|| absolute("HOME").map(|home| home.join(".local").join("share")))
            .ok_or(Error::UserData)?;
        Ok(Self::new(data.join(APPLICATION_ID)))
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
        Arc::new(SystemZone)
    }

    fn effects(
        &self,
        sink: ehviewer_effects::event::Sink,
    ) -> Arc<dyn ehviewer_effects::port::Effects> {
        drop(sink);
        Arc::new(ehviewer_effects::desktop::Desktop::host())
    }

    fn download_location(&self, target: &Target) -> io::Result<Arc<dyn Location>> {
        match target {
            Target::Directory(path) => {
                fs::create_dir_all(path)?;
                Ok(Arc::new(HostLocation::new(path)))
            }
            Target::Tree(_) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "document trees exist on Android only",
            )),
        }
    }
}

#[cfg(test)]
mod tests;
