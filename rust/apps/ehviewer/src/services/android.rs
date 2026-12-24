//! The Android platform of the services: the application's directories, the
//! `WebView` cookie store and the download location the user granted.

use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Command;
use std::sync::Arc;

use ehviewer_android::cookies::{WebViewCookies, WebViewJar};
use ehviewer_android::daily::{self, Notifications, Notifier};
use ehviewer_android::environment;
use ehviewer_android::images::android_images;
use ehviewer_android::location::display;
use ehviewer_android::location::{Location, Permissions, Tree};
use ehviewer_android::location::{choose_directory, choose_tree};
use ehviewer_android::proxy::SystemProxy;
use ehviewer_android::runtime::{self, Runtime};
use ehviewer_android::saf::{self, ContentStore, TreePermissions};
use ehviewer_android::trust::SystemStore;
use ehviewer_android::webview::{AndroidSurface, JarCookies};
use ehviewer_data::clock::Zone;
use ehviewer_data::dawn::Schedule;
use ehviewer_download::{Manager, Service};
use ehviewer_effects::event::Sink;
use ehviewer_effects::port::{Effects, Unsupported};
use ehviewer_http::{CookieJar, ProxySource, TrustStore, trust};
use ehviewer_reader::decode::{Device, PlatformDecoder};
use ehviewer_screens::env::{Settings, Sink as PageSink, WebPage, WebPages};
use ehviewer_storage::writer::{JournalMode, Platform};
use tokio::runtime::Handle;

use super::location::{Locations, Target};
use super::system_log::SystemLog;
use super::{DailyScheduler, Environment, Error, EventNotices, Host, Identity, Package, Starter};

/// The `WebView` cookie store as the account of the application.
struct WebViewIdentity(Arc<WebViewJar>);

impl Identity for WebViewIdentity {
    fn has_signed_in(&self) -> bool {
        self.0.has_signed_in()
    }

    fn remove_all_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.0.remove_all_cookies())
    }

    fn flush(&self) {
        self.0.flush();
    }
}

/// The `WebView` of the sign-in page on the activity.
struct SignInPages {
    runtime: &'static Runtime,
    jar: Arc<WebViewJar>,
    web_view_version: String,
}

impl WebPages for SignInPages {
    fn open(&self, events: PageSink) -> Option<WebPage> {
        match AndroidSurface::new(self.runtime, events) {
            Ok(surface) => Some(WebPage {
                surface: Box::new(surface),
                cookies: Box::new(JarCookies(Arc::clone(&self.jar))),
                settings: Settings::new(&self.web_view_version),
            }),
            Err(error) => {
                log::error!("sign-in page: {error}");
                None
            }
        }
    }
}

/// The default time zone of the device.
struct DeviceZone(&'static Runtime);

impl Zone for DeviceZone {
    fn offset_seconds(&self, epoch_seconds: i64) -> i32 {
        environment::offset_seconds(self.0, epoch_seconds)
            .inspect_err(|error| log::error!("time zone: {error}"))
            .unwrap_or_default()
    }
}

/// The unique periodic job of the daily check in `WorkManager`.
struct DailyJob(&'static Runtime);

impl DailyScheduler for DailyJob {
    fn schedule(&self, schedule: Option<&Schedule>) -> Result<(), Error> {
        daily::update(self.0, schedule).map_err(|error| Error::PlatformCall {
            step: "daily check schedule",
            cause: error.cause(),
        })
    }
}

/// The notification of an event pane, the same one the daily check worker
/// posts.
struct Panes(Notifications);

impl EventNotices for Panes {
    fn post(&self, html: &str) {
        let posted = self.0.parse(html).and_then(|notice| self.0.post(notice));
        if let Err(error) = posted {
            log::error!("event notification: {error}");
        }
    }
}

/// What each thread of the services' runtime does first: it takes the
/// priority of an ordinary application thread in place of the one it
/// started with.
pub(super) fn thread_started() {
    let reset = runtime::installed().map(ehviewer_android::threads::reset_priority);
    if let Some(Err(error)) = reset {
        log::debug!("thread priority: {}", error.cause());
    }
}

/// The platform of the Android application.
pub struct Android {
    runtime: &'static Runtime,
    environment: Environment,
    jar: Arc<WebViewJar>,
    external_storage: PathBuf,
    external_caches: Vec<PathBuf>,
}

impl Android {
    /// The platform of the installed JNI runtime.
    ///
    /// # Errors
    /// [`Error::Platform`] before the runtime is installed,
    /// [`Error::PlatformCall`] when the device facts cannot be read.
    pub fn installed() -> Result<Self, Error> {
        let runtime = runtime::installed().ok_or(Error::Platform(io::ErrorKind::NotConnected))?;
        let facts = environment::read(runtime).map_err(|error| Error::PlatformCall {
            step: "environment",
            cause: error.cause(),
        })?;
        let downloads = facts
            .external_files_dir
            .as_ref()
            .unwrap_or(&facts.files_dir)
            .join("download");
        let device_info = facts.build_fields;
        Ok(Self {
            runtime,
            environment: Environment {
                databases: facts.files_dir.with_file_name("databases"),
                files: facts.files_dir,
                cache: facts.cache_dir,
                external_files: facts.external_files_dir,
                external_cache: facts.external_cache_dir,
                downloads,
                chrome_version: facts.webview_version,
                routes: Vec::new(),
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
                low_ram: facts.low_ram,
                app_max_memory: facts.max_memory,
                total_memory: facts.total_memory,
                package: Package {
                    name: facts.package.name,
                    version_name: facts.package.version_name,
                    version_code: facts.package.version_code,
                },
                device_info,
            },
            jar: Arc::new(WebViewCookies::new(runtime).jar()),
            external_storage: facts.external_storage_dir,
            external_caches: facts.external_cache_dirs,
        })
    }
}

/// The grants of document trees through the application's content resolver,
/// and the storage volumes their paths are shown below.
struct TreeLocations {
    runtime: &'static Runtime,
    external_storage: PathBuf,
    external_caches: Vec<PathBuf>,
}

impl Locations for TreeLocations {
    fn choose_tree(&self, tree: &str) -> io::Result<Target> {
        let location = choose_tree(
            &TreePermissions::new(self.runtime),
            &ContentStore::new(self.runtime),
            tree,
        )?;
        Ok(match location {
            Location::Tree(tree) => Target::Tree(tree.uri),
            Location::Directory(path) => Target::Directory(path),
        })
    }

    fn choose_directory(&self, path: &std::path::Path) -> io::Result<Target> {
        match choose_directory(path)? {
            Location::Directory(path) => Ok(Target::Directory(path)),
            Location::Tree(tree) => Ok(Target::Tree(tree.uri)),
        }
    }

    fn release_trees(&self) -> io::Result<()> {
        let permissions = TreePermissions::new(self.runtime);
        for tree in permissions.held()? {
            permissions.release(&tree)?;
        }
        Ok(())
    }

    fn reach(&self, target: &Target) -> io::Result<Arc<dyn ehviewer_download::Location>> {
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

    fn shown_document(&self, uri: &str) -> String {
        display::shown(uri, &self.external_storage, &self.external_caches)
    }

    fn shown(&self, target: &Target) -> String {
        match target {
            Target::Directory(path) => path.display().to_string(),
            Target::Tree(uri) => {
                let root = TreePermissions::new(self.runtime)
                    .root(uri)
                    .unwrap_or_else(|_| uri.clone());
                display::shown(&root, &self.external_storage, &self.external_caches)
            }
        }
    }
}

/// `logcat -d`: the device's log as it is now.
struct Logcat;

impl SystemLog for Logcat {
    fn dump(&self, out: &mut dyn io::Write) -> io::Result<()> {
        let output = Command::new("logcat").arg("-d").output()?;
        out.write_all(&output.stdout)
    }
}

impl Host for Android {
    fn environment(&self) -> &Environment {
        &self.environment
    }

    fn cookies(&self) -> Arc<dyn CookieJar> {
        Arc::clone(&self.jar) as Arc<dyn CookieJar>
    }

    fn proxy(&self) -> Option<Arc<dyn ProxySource>> {
        Some(Arc::new(SystemProxy::new(self.runtime)))
    }

    fn trust_store(&self) -> Option<Arc<dyn TrustStore>> {
        let store = Arc::new(SystemStore::new(self.runtime));
        trust::store_at(self.environment.device.sdk, store)
    }

    fn identity(&self) -> Arc<dyn Identity> {
        Arc::new(WebViewIdentity(Arc::clone(&self.jar)))
    }

    fn zone(&self) -> Arc<dyn Zone> {
        Arc::new(DeviceZone(self.runtime))
    }

    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        Some(Arc::new(SignInPages {
            runtime: self.runtime,
            jar: Arc::clone(&self.jar),
            web_view_version: self.environment.chrome_version.clone(),
        }))
    }

    fn platform_decoder(&self) -> Option<Arc<dyn PlatformDecoder>> {
        Some(Arc::new(android_images(
            self.runtime,
            self.environment.device.sdk,
        )))
    }

    fn attach_downloads(
        &self,
        downloads: &Arc<Manager>,
        handle: &Handle,
    ) -> Result<Option<Starter>, Error> {
        let controller = ehviewer_android::service::install(
            self.runtime,
            Arc::new(Service::new(Arc::clone(downloads))),
            handle.clone(),
        )
        .map_err(|error| Error::PlatformCall {
            step: "download service",
            cause: error.cause(),
        })?;
        let starter: Starter = Arc::new(move |command| {
            let controller = Arc::clone(&controller);
            Box::pin(async move {
                // A command dropped with the runtime has nobody to tell.
                controller.start(command).await.unwrap_or(Ok(()))
            })
        });
        Ok(Some(starter))
    }

    fn locations(&self) -> Arc<dyn Locations> {
        Arc::new(TreeLocations {
            runtime: self.runtime,
            external_storage: self.external_storage.clone(),
            external_caches: self.external_caches.clone(),
        })
    }

    fn system_log(&self) -> Option<Arc<dyn SystemLog>> {
        Some(Arc::new(Logcat))
    }

    fn daily_scheduler(&self) -> Option<Arc<dyn DailyScheduler>> {
        Some(Arc::new(DailyJob(self.runtime)))
    }

    fn event_notices(&self) -> Option<Arc<dyn EventNotices>> {
        Some(Arc::new(Panes(Notifications::new(self.runtime))))
    }

    fn effects(&self, sink: Sink) -> Arc<dyn Effects> {
        match ehviewer_android::effects::install(self.runtime, sink) {
            Ok(effects) => effects,
            Err(error) => {
                log::error!("platform effects: {error}");
                Arc::new(Unsupported)
            }
        }
    }
}
