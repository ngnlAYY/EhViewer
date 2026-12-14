//! The Android platform of the services: the application's directories, the
//! `WebView` cookie store and the download location the user granted.

use std::io;
use std::sync::Arc;

use ehviewer_android::cookies::WebViewCookies;
use ehviewer_android::daily;
use ehviewer_android::environment;
use ehviewer_android::location::{Location, Permissions, Tree};
use ehviewer_android::runtime::{self, Runtime};
use ehviewer_android::saf::{self, TreePermissions};
use ehviewer_http::CookieJar;
use ehviewer_reader::decode::Device;
use ehviewer_storage::writer::{JournalMode, Platform};

use super::Error;
use super::location::Target;
use super::{Environment, Host, Startup};

/// The platform of the Android application.
pub struct Android {
    runtime: &'static Runtime,
    environment: Environment,
    jar: Arc<dyn CookieJar>,
}

impl Android {
    /// The platform of the installed JNI runtime.
    ///
    /// # Errors
    /// [`Error::Platform`] before the runtime is installed or when a platform
    /// call fails.
    pub fn installed() -> Result<Self, Error> {
        let runtime = runtime::installed().ok_or(Error::Platform(io::ErrorKind::NotConnected))?;
        let facts = environment::read(runtime).map_err(|error| Error::Platform(error.kind()))?;
        let downloads = facts
            .external_files_dir
            .as_ref()
            .unwrap_or(&facts.files_dir)
            .join("download");
        Ok(Self {
            runtime,
            environment: Environment {
                databases: facts.files_dir.with_file_name("databases"),
                files: facts.files_dir,
                cache: facts.cache_dir,
                downloads,
                chrome_version: facts.webview_version,
                database: Platform {
                    journal: if facts.low_ram {
                        JournalMode::Truncate
                    } else {
                        JournalMode::WriteAheadLogging
                    },
                    page_size: facts.page_size,
                    locale: facts.locale,
                },
                device: Device {
                    sdk: facts.sdk,
                    screen_width: facts.screen_width,
                    screen_height: facts.screen_height,
                },
                app_max_memory: facts.max_memory,
                total_memory: facts.total_memory,
            },
            jar: Arc::new(WebViewCookies::new(runtime).jar()),
        })
    }
}

impl Host for Android {
    fn environment(&self) -> &Environment {
        &self.environment
    }

    fn cookies(&self) -> Arc<dyn CookieJar> {
        Arc::clone(&self.jar)
    }

    fn download_location(
        &self,
        target: &Target,
    ) -> io::Result<Arc<dyn ehviewer_download::Location>> {
        let location = match target {
            Target::Directory(path) => {
                std::fs::create_dir_all(path)?;
                Location::Directory(path.clone())
            }
            Target::Tree(uri) => Location::Tree(Tree {
                root: TreePermissions::new(self.runtime).root(uri)?,
                uri: uri.clone(),
            }),
        };
        Ok(saf::download_location(self.runtime, &location))
    }

    fn started(&self, startup: &Startup) {
        if let Err(error) = daily::update(
            self.runtime,
            startup.request_news,
            startup.request_news_time,
        ) {
            log::error!("{error}");
        }
    }
}
