//! The application's services, built once per process and independent of the
//! UI toolkit.
//!
//! [`Services::start`] opens the application's state in a fixed order: the
//! settings file, the cookie store of the [`Host`], the HTTP transport and the
//! site engine, the database (created, migrated and validated on open), the
//! data services, the download library (which restores the list from the
//! database), the spider registry with its read cache, the download queue and
//! the reader's loaders. The scratch directory is emptied last. Starting reads
//! and writes only the files under the host's [`Environment`]; a second start
//! over the same directories finds the state the first one left.
//!
//! - `environment`: the [`Environment`] a [`Host`] reports.
//! - `desktop`: [`Desktop`], the host application's platform.
//! - `android`: the Android platform (Android builds only).
//! - `layout`: the paths below the environment's directories.
//! - `startup`: the settings read while starting.
//! - `location`: the download location the settings name.
//! - `daily`: the schedule of the daily event check as data.
//! - `loaders`: the factory of the reader's page loaders.

#[cfg(target_os = "android")]
pub mod android;
pub mod daily;
pub mod desktop;
mod environment;
mod error;
pub mod layout;
pub mod loaders;
pub mod location;
pub mod startup;

use std::io;
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::clock::{Clock, UtcClock};
use ehviewer_database::schema::Database;
use ehviewer_download::{Library, Location, Manager, Pacing, SystemClock};
use ehviewer_engine::Engine;
use ehviewer_http::{Config, CookieJar};
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{Downloads, Registry};
use ehviewer_storage::writer::{self, Writer};

pub use daily::DailyCheck;
pub use desktop::Desktop;
pub use environment::Environment;
pub use error::Error;
pub use layout::Layout;
pub use loaders::Loaders;
pub use location::Target;
pub use startup::Startup;

/// The platform side of the services: where files live, which cookie store the
/// transport uses and how a download location is reached.
pub trait Host {
    /// The directories and device facts.
    fn environment(&self) -> &Environment;

    /// The cookie store of the transport; every call returns the same store.
    fn cookies(&self) -> Arc<dyn CookieJar>;

    /// The download directories of `target`.
    ///
    /// # Errors
    /// Any failure to reach or create the location.
    fn download_location(&self, target: &Target) -> io::Result<Arc<dyn Location>>;

    /// Called once the services started, with the settings they read; a
    /// platform that runs background work schedules it here.
    fn started(&self, _startup: &Startup) {}
}

/// The running application's services; the UI layer holds one.
pub struct Services {
    /// The site engine and its transport.
    pub engine: Engine,
    /// The data services around the engine.
    pub data: Arc<Data>,
    /// The spider registry, reading through the read cache.
    pub registry: Arc<Registry>,
    /// The download queue over the restored download list.
    pub downloads: Arc<Manager>,
    /// The reader's page loaders.
    pub loaders: Loaders,
    /// The settings read while starting.
    pub startup: Startup,
    /// The daily event check to schedule; `None` while it is off.
    pub daily_check: Option<DailyCheck>,
    /// The files the services opened.
    pub layout: Layout,
}

impl Services {
    /// Starts the services on `host`.
    ///
    /// # Errors
    /// The [`Error`] of the first step that fails: a directory or the database
    /// file that cannot be created, an unreadable settings file or an unusable
    /// setting, an HTTP transport that cannot be built, a database that cannot
    /// be opened or migrated, a download location or cache directory that
    /// cannot be reached, or a download list that cannot be restored.
    pub fn start(host: &dyn Host) -> Result<Self, Error> {
        let environment = host.environment();
        let layout = Layout::of(environment);
        layout.create()?;

        let preferences = PreferencesFile::new(&layout.settings).read()?;
        let startup = Startup::from_preferences(&preferences)?;

        let mut config = Config::new(environment.chrome_version.clone());
        config.desktop_site = startup.desktop_site;
        let engine = Engine::new(config, host.cookies())?;

        let clock = Arc::new(UtcClock);
        let data = Arc::new(Data::new(
            engine.clone(),
            open_database(&layout, environment)?,
            PreferencesFile::new(&layout.settings),
            Arc::clone(&clock) as Arc<dyn Clock>,
        ));
        let daily_check = DailyCheck::plan(&startup, clock.now_millis().div_euclid(1000), 0)?;

        let target = Target::from_preferences(&preferences, &environment.downloads)?;
        let location = host
            .download_location(&target)
            .map_err(|error| Error::Location(error.kind()))?;
        let library = Library::open(
            open_database(&layout, environment)?,
            location,
            PreferencesFile::new(&layout.settings),
            Arc::new(SystemClock),
        )?;

        let site = data.settings().gallery_site()?;
        let registry = Arc::new(Registry::new(
            ehviewer_spider::Services {
                engine: engine.clone(),
                downloads: Arc::clone(&library) as Arc<dyn Downloads>,
                image_cache: Arc::new(
                    DiskCache::images(&layout.image_cache, startup.read_cache_mib)
                        .map_err(|error| Error::Cache(error.kind()))?,
                ),
                info_cache: Arc::new(
                    DiskCache::info(&layout.info_cache)
                        .map_err(|error| Error::Cache(error.kind()))?,
                ),
            },
            library
                .settings()?
                .spider_config(site, &ehviewer_spider::Config::new(site)),
        ));
        let downloads = Manager::new(
            library,
            Arc::clone(&registry),
            engine.clone(),
            site,
            Pacing::default(),
        )?;
        let loaders = Loaders::new(
            registry.clone(),
            &startup,
            environment.device,
            environment.app_max_memory,
            environment.total_memory,
        );

        layout.clear_temp()?;
        host.started(&startup);
        Ok(Self {
            engine,
            data,
            registry,
            downloads,
            loaders,
            startup,
            daily_check,
            layout,
        })
    }
}

/// A writer of the `EhDatabase` file under `layout`.
fn open_database(layout: &Layout, environment: &Environment) -> Result<Writer, Error> {
    Ok(writer::open(
        &layout.database,
        Database::Eh,
        &environment.database,
    )?)
}

#[cfg(test)]
mod tests;
