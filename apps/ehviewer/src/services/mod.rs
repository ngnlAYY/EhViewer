//! The application's services, built once per process and independent of the
//! UI toolkit.
//!
//! [`Services::start` ](Services::start) opens the application's state in a fixed
//! order: the directories and the database file, the settings file with its
//! repairs, the crash handler and the log switch, the cookie store of the
//! [`Host`], the HTTP transport and the site engine, the database (created,
//! migrated and validated on open), the data services in the time zone of the
//! device, the download library (which restores the list from the database),
//! the spider registry with its read cache, the download queue, the reader's
//! loaders with the platform's image decoder, and the thumbnail cache. It then
//! returns; the rest runs in the background (see [`background`]): the session
//! is restored, then the tag dictionary is refreshed beside the preparation of
//! the download list, the cleanup of reports and scratch directories and the
//! daily event check. Starting reads and writes only the files under the
//! host's [`Environment`]; a second start over the same directories finds the
//! state the first one left.
//!
//! - `build`: the commit and the channel the application was built from.
//! - `environment`: the [`Environment`] a [`Host`] reports.
//! - `desktop`: [`Desktop`], the host application's platform.
//! - `android`: the Android platform (Android builds only).
//! - `layout`: the paths below the environment's directories.
//! - `databases`: the opening of the database files.
//! - `startup`: the settings read while starting and when a loader opens.
//! - `changes`: the settings the screens change, with their effects on the
//!   platform.
//! - `live`: the settings read where they are used.
//! - `repair`: the repairs of the stored settings.
//! - `session`: the sign-in state reconciled with the cookies, kept in the
//!   settings file for the session controller.
//! - `tags`: the tag translation database and its refresh.
//! - `cleanup`: the reports, the media marker and the scratch directories.
//! - `crash`: the crash reports and the log capture.
//! - `background`: the tasks that run after the services are returned.
//! - `zone`: the host's time zone.
//! - `location`: the download location the settings name.
//! - `daily`: [`DailyScheduler`], the platform's scheduler of the daily event
//!   check.
//! - `process`: [`Process`], the one set of services of the process.
//! - `loaders`: the factory of the reader's page loaders.
//! - `thumbnails`: [`Images`], the thumbnail and image loader.
//! - `update`: the updater's release server and installed build.
//!
//! The [`Host`] also supplies the platform effects ([`Services::effects`]),
//! whose later answers are read once with [`Services::take_events`].

#[cfg(target_os = "android")]
pub mod android;
pub mod background;
pub mod build;
pub(crate) mod changes;
pub mod cleanup;
pub mod crash;
pub mod daily;
mod databases;
pub mod desktop;
mod environment;
mod error;
pub mod layout;
mod live;
pub mod loaders;
pub mod location;
pub mod parse_errors;
pub mod process;
pub mod repair;
pub mod session;
pub mod startup;
mod stored;
pub mod tags;
#[cfg(test)]
pub(crate) mod testing;
pub mod thumbnails;
pub mod update;
pub mod zone;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::clock::{Clock, LocalClock, Zone};
use ehviewer_data::remembered::Remembered;
use ehviewer_data::search_history::SearchHistory;
use ehviewer_data::session::SessionController;
use ehviewer_download::{Library, Location, Manager, Pacing, SystemClock};
use ehviewer_effects::event::{Events, Sink};
use ehviewer_effects::port::{Effects, Unsupported};
use ehviewer_engine::Engine;
use ehviewer_http::{Config, CookieJar};
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_reader::decode::PlatformDecoder;
use ehviewer_screens::env::WebPages;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{BlobCache, Downloads, Registry};
use ehviewer_updater::{Endpoint, Updater};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::task::JoinHandle;

pub use background::Progress;
pub use build::Build;
pub use daily::DailyScheduler;
pub use desktop::Desktop;
pub use environment::{Environment, Package};
pub use error::Error;
pub use layout::Layout;
pub use loaders::Loaders;
pub use location::{FileLocations, Locations, Target};
pub use process::{Process, process};
pub use session::Identity;
pub use startup::Startup;
pub use tags::TagDatabase;
pub use thumbnails::Images;

/// The most bytes the thumbnail cache holds.
const THUMB_CACHE_BYTES: u64 = 80 * 1024 * 1024;

/// The platform side of the services: where files live, which cookie store the
/// transport uses, how a download location is reached and which time zone the
/// device is in.
pub trait Host {
    /// The directories and device facts.
    fn environment(&self) -> &Environment;

    /// The cookie store of the transport; every call returns the same store.
    fn cookies(&self) -> Arc<dyn CookieJar>;

    /// The account the cookie store holds.
    fn identity(&self) -> Arc<dyn Identity>;

    /// The time zone of the device.
    fn zone(&self) -> Arc<dyn Zone>;

    /// The download directories of `target`.
    ///
    /// # Errors
    /// Any failure to reach or create the location.
    fn download_location(&self, target: &Target) -> io::Result<Arc<dyn Location>>;

    /// The server that publishes the application's releases; the
    /// repository's GitHub API unless a host says otherwise.
    fn update_endpoint(&self) -> Endpoint {
        update::endpoint()
    }

    /// The decoder of the formats only the platform reads, when the device
    /// has one.
    fn platform_decoder(&self) -> Option<Arc<dyn PlatformDecoder>> {
        None
    }

    /// Connects the platform to the download manager, such as the foreground
    /// service that keeps downloads alive; `handle` runs its tasks.
    ///
    /// # Errors
    /// [`Error::Platform`] when the platform refuses.
    fn attach_downloads(&self, _downloads: &Arc<Manager>, _handle: &Handle) -> Result<(), Error> {
        Ok(())
    }

    /// The platform's scheduler of the daily event check, when it has one.
    fn daily_scheduler(&self) -> Option<Arc<dyn DailyScheduler>> {
        None
    }

    /// The platform's `WebView` of the site's sign-in page, when it has one.
    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        None
    }

    /// How the platform grants a download location; plain directories unless
    /// a host says otherwise.
    fn locations(&self) -> Arc<dyn Locations> {
        Arc::new(FileLocations)
    }

    /// The platform effects the screens request (clipboard, share, browser,
    /// settings, pickers, permissions, authentication, window and language);
    /// the answers that come later are sent to `sink`. A host without them
    /// answers every request with `Unsupported`.
    fn effects(&self, sink: Sink) -> Arc<dyn Effects> {
        drop(sink);
        Arc::new(Unsupported)
    }
}

/// The running application's services; the UI layer holds one.
pub struct Services {
    /// The site engine and its transport.
    pub engine: Engine,
    /// The data services around the engine.
    pub data: Arc<Data>,
    /// The session: restore, sign-in, guest mode, sign-out and the profile.
    pub session: Arc<SessionController>,
    /// The spider registry, reading through the read cache.
    pub registry: Arc<Registry>,
    /// The download queue over the restored download list.
    pub downloads: Arc<Manager>,
    /// The reader's page loaders.
    pub loaders: Loaders,
    /// The settings read while starting.
    pub startup: Startup,
    /// The updater: the release check, the package download and the install
    /// steps. Nothing runs by itself; the screens call it.
    pub updater: Arc<Updater>,
    /// The files the services opened.
    pub layout: Layout,
    /// The settings file every part of the application shares.
    pub settings: SharedPreferences,
    /// The tag translations.
    pub tags: Arc<TagDatabase>,
    /// The cache of thumbnails, limited to 80 MiB.
    pub thumbs: Arc<DiskCache>,
    /// The thumbnail and image loader over the cache of thumbnails.
    pub images: Images,
    /// The clock in the time zone of the device.
    pub clock: Arc<dyn Clock>,
    /// The platform effects the screens request.
    pub effects: Arc<dyn Effects>,
    pub(crate) web_pages: Option<Arc<dyn WebPages>>,
    /// The download directory used while no location is set.
    pub(crate) default_downloads: PathBuf,
    pub(crate) sdk: u32,
    pub(crate) locations: Arc<dyn Locations>,
    /// The category and the advanced options the search filter keeps.
    pub(crate) remembered: Arc<Remembered>,
    /// The advanced options' search-in flags, which live as long as the
    /// process.
    pub(crate) search_flags: Arc<std::sync::Mutex<i32>>,
    /// The recorded searches; none when the database cannot be opened.
    pub(crate) search_history: Option<Arc<SearchHistory>>,
    events: std::sync::Mutex<Option<Events>>,
    pub(crate) scheduler: Option<Arc<dyn DailyScheduler>>,
    pub(crate) progress: Arc<Progress>,
    background: std::sync::Mutex<Option<JoinHandle<()>>>,
    runtime: Option<Runtime>,
}

impl Services {
    /// Starts the services on `host`.
    ///
    /// # Errors
    /// The [`Error`] of the first step that fails: a directory or the database
    /// file that cannot be created, an unreadable settings file or an unusable
    /// setting, a runtime that cannot be built, an HTTP transport that cannot
    /// be built, a database that cannot be opened or migrated, a download
    /// location or cache directory that cannot be reached, or a download list
    /// that cannot be restored.
    pub fn start(host: &dyn Host) -> Result<Self, Error> {
        Self::start_with(host, true)
    }

    /// Starts the services on `host` in a process the platform started for a
    /// background job: the job exists, so the daily check is not scheduled
    /// again. Otherwise like [`Services::start`].
    ///
    /// # Errors
    /// The same as [`Services::start`].
    pub fn start_for_job(host: &dyn Host) -> Result<Self, Error> {
        Self::start_with(host, false)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the start order is one sequence of dependent steps"
    )]
    fn start_with(host: &dyn Host, schedule_daily_check: bool) -> Result<Self, Error> {
        let environment = host.environment();
        let layout = Layout::of(environment);
        layout.create()?;

        let clock: Arc<dyn Clock> = Arc::new(LocalClock::new(host.zone()));
        crash::install(layout.crash.clone().map(|directory| {
            crash::Reporter::new(
                directory,
                Arc::clone(&clock),
                environment.package.clone(),
                environment.device_info.clone(),
                (environment.app_max_memory, environment.total_memory),
            )
        }));
        let settings = SharedPreferences::new(&layout.settings);
        repair::initialize(&settings, environment.country())?;
        let preferences = settings.read()?;
        let startup = Startup::from_preferences(&preferences)?;
        crash::set_enabled(startup.save_crash_log);

        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("ehviewer-background")
            .enable_all()
            .build()?;

        let mut config = Config::new(environment.chrome_version.clone());
        config.desktop_site = startup.desktop_site;
        config.routes.clone_from(&environment.routes);
        let engine = Engine::new(config, host.cookies())?;
        engine.follow_desktop_site(live::desktop_site(settings.clone()));
        if let Some(directory) = layout.parse_error.clone() {
            engine.set_parse_error_sink(Arc::new(parse_errors::ParseErrorFiles::new(
                directory,
                settings.clone(),
                Arc::clone(&clock),
            )));
        }

        let data = Arc::new(Data::new(
            engine.clone(),
            databases::open_database(&layout, environment)?,
            settings.clone(),
            Arc::clone(&clock),
        ));
        let remembered = Arc::new(Remembered::new(SharedPreferences::new(&layout.remembered)));
        let search_history = databases::open_search_history(&layout, environment, &clock);
        let daily_check = daily::plan(startup.request_news, startup.request_news_time, &*clock)?;
        let updater = Arc::new(Updater::new(
            engine.clone(),
            host.update_endpoint(),
            update::installed(environment, Build::current()),
            settings.clone(),
        ));

        let target = Target::from_preferences(&preferences, &environment.downloads)?;
        let location = host
            .download_location(&target)
            .map_err(|error| Error::Location(error.kind()))?;
        let library = Library::open(
            databases::open_database(&layout, environment)?,
            location,
            settings.clone(),
            Arc::new(SystemClock),
        )?;

        let stored = Arc::new(ehviewer_data::settings::Settings::new(settings.clone()));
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
            live::spider(Arc::clone(&library), Arc::clone(&stored), host.cookies())?,
        ));
        let downloads = Manager::new(
            Arc::clone(&library),
            Arc::clone(&registry),
            engine.clone(),
            live::site(stored)?,
            Pacing::default(),
        )?;
        host.attach_downloads(&downloads, runtime.handle())?;
        let loaders = Loaders::new(
            Arc::clone(&registry),
            settings.clone(),
            environment.device,
            (environment.app_max_memory, environment.total_memory),
            host.platform_decoder(),
        );
        let thumbs = Arc::new(
            DiskCache::new(&layout.thumb_cache, THUMB_CACHE_BYTES)
                .map_err(|error| Error::Cache(error.kind()))?,
        );
        let images = Images::new(
            environment,
            engine.clone(),
            Arc::clone(&thumbs) as Arc<dyn BlobCache>,
            Arc::clone(downloads.library()),
            host.platform_decoder(),
        );
        let tags = Arc::new(TagDatabase::new(
            layout.tag_translations.clone(),
            tags::Source::translations(),
        ));

        let (sink, events) = ehviewer_effects::event::channel();
        let effects = host.effects(sink);

        let identity = host.identity();
        let session = Arc::new(SessionController::new(Arc::new(session::Store::new(
            settings.clone(),
            Arc::clone(&identity),
        ))));
        let progress = Arc::new(Progress::default());
        let background = runtime.spawn(background::run(background::Job {
            settings: settings.clone(),
            identity,
            session: Arc::clone(&session),
            engine: engine.clone(),
            data: Arc::clone(&data),
            library,
            tags: Arc::clone(&tags),
            layout: layout.clone(),
            progress: Arc::clone(&progress),
        }));
        let scheduler = host.daily_scheduler();
        if let (true, Some(scheduler)) = (schedule_daily_check, &scheduler)
            && let Err(error) = scheduler.schedule(daily_check.as_ref())
        {
            log::error!("daily check job: {error}");
        }
        Ok(Self {
            engine,
            data,
            session,
            registry,
            downloads,
            loaders,
            startup,
            updater,
            layout,
            settings,
            tags,
            thumbs,
            images,
            clock,
            effects,
            web_pages: host.web_pages(),
            default_downloads: environment.downloads.clone(),
            sdk: environment.device.sdk,
            locations: host.locations(),
            remembered,
            search_flags: Arc::default(),
            search_history,
            events: std::sync::Mutex::new(Some(events)),
            scheduler,
            progress,
            background: std::sync::Mutex::new(Some(background)),
            runtime: Some(runtime),
        })
    }

    /// The handle of the runtime the services' tasks run on.
    ///
    /// # Panics
    /// Never: the runtime lives until the services are dropped.
    #[must_use]
    pub fn handle(&self) -> Handle {
        self.runtime
            .as_ref()
            .expect("the runtime lives as long as the services")
            .handle()
            .clone()
    }

    /// Whether the download list is prepared for the screens.
    #[must_use]
    pub fn initialized(&self) -> bool {
        self.progress.initialized()
    }

    /// The answers of the platform effects that wait for the user (a picked
    /// directory, a permission, an authentication), in the order they came.
    /// The first call returns them; later calls return `None`.
    #[must_use]
    pub fn take_events(&self) -> Option<Events> {
        self.events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// The event notices the daily check found since the last call.
    #[must_use]
    pub fn take_event_notices(&self) -> Vec<String> {
        self.progress.take_notices()
    }

    /// Blocks until the startup tasks have ended; they end by themselves.
    ///
    /// # Panics
    /// When called from a thread that runs a task of an async runtime.
    pub fn wait_for_background(&self) {
        let task = self
            .background
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let (Some(task), Some(runtime)) = (task, &self.runtime) {
            let _ = runtime.block_on(task);
        }
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[cfg(test)]
mod tests;
