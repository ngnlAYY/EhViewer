//! The application's services, built once per process and independent of the
//! UI toolkit.
//!
//! [`Services::start`](Services::start) opens the application's state in a fixed
//! order: the directories and the database file, the settings file with its
//! repairs, the crash handler and the log switch, the cookie store of the
//! [`Host`], the HTTP transport and the site engine, the database (created,
//! migrated and validated on open), the data services in the time zone of the
//! device, the download library (which restores the list from the database),
//! the spider registry with its read cache, the download queue, the reader's
//! loaders with the platform's image decoder, and the thumbnail cache. It then
//! returns; the rest runs in the background (see [`background`]): the download
//! list is prepared and reports and scratch directories are cleaned while the
//! session is restored, and the tag dictionary refresh and the daily event
//! check follow the restore. Starting reads and writes only the files under the
//! host's [`Environment`]; a second start over the same directories finds the
//! state the first one left.
//!
//! Changed settings and visited galleries are in memory at once and written
//! behind their callers; [`Services::flush`] waits for them.
//!
//! - `build`: the commit and the channel the application was built from.
//! - `environment`: the [`Environment`] a [`Host`] reports.
//! - `android`: the Android platform (Android builds only).
//! - `layout`: the paths below the environment's directories.
//! - `databases`: the opening of the database files.
//! - `startup`: the settings read while starting and when a loader opens.
//! - `changes`: the settings the screens change, with their effects on the
//!   platform.
//! - `live`: the settings read where they are used.
//! - `repair`: the repairs of the stored settings.
//! - `visits`: [`VisitLog`], the history visits on their way to the database.
//! - `caches`: the disk caches, scanned at once.
//! - `session`: the sign-in state reconciled with the cookies, kept in the
//!   settings file for the session controller.
//! - `tags`: the tag translation database and its refresh.
//! - `cleanup`: the reports, the media marker and the scratch directories.
//! - `crash`: the crash reports and the log capture.
//! - `background`: the tasks that run after the services are returned.
//! - `host`: [`Host`], the platform the services run on.
//! - `location`: the download location the settings name.
//! - `system_log`: [`SystemLog`], the log of the whole device.
//! - `daily`: [`DailyScheduler`], the platform's scheduler of the daily event
//!   check, and [`EventNotices`], its notification of an event pane.
//! - `process`: [`Process`], the one set of services of the process.
//! - `loaders`: the factory of the reader's page loaders.
//! - `thumbnails`: [`Images`], the thumbnail and image loader.
//! - `update`: the updater's release server and installed build.
//!
//! The [`Host`] also supplies the platform effects ([`Services::effects`]),
//! whose later answers are read once with [`Services::take_events`].

#[cfg(target_os = "android")]
pub mod android;
mod caches;
mod error;
mod host;
pub mod media;
pub mod platform;
pub mod runtime;
pub mod state;
#[cfg(test)]
pub(crate) mod testing;

pub use media::{loaders, location, tags, thumbnails};
#[cfg(test)]
pub use platform::desktop;
pub use platform::{environment, layout};
pub use runtime::{
    background, build, cleanup, crash, daily, parse_errors, process, system_log, update,
};
pub(crate) use state::changes;
pub use state::{databases, live, repair, session, startup, visits};

use std::path::PathBuf;
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::clock::{Clock, LocalClock};
use ehviewer_data::remembered::Remembered;
use ehviewer_data::search_history::SearchHistory;
use ehviewer_data::session::SessionController;
use ehviewer_download::{HostLocation, Library, Location, Manager, Pacing};
use ehviewer_effects::event::Events;
use ehviewer_effects::port::Effects;
use ehviewer_engine::Engine;
use ehviewer_http::Config;
use ehviewer_i18n::Locale;
use ehviewer_locks::Locked;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::WebPages;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{BlobCache, Downloads, Registry};
use ehviewer_storage::writer::Platform;
use ehviewer_updater::Updater;
use tokio::runtime::{Builder, Handle, Runtime};

pub use background::Progress;
pub use build::Build;
pub use daily::{DailyScheduler, EventNotices};
#[cfg(test)]
pub use desktop::Desktop;
pub use environment::{Environment, Package};
pub use error::Error;
pub use host::{Host, Starter};
pub use layout::Layout;
pub use loaders::Loaders;
pub use location::{FileLocations, Locations, Moving, Target};
pub use process::{Process, process};
pub use session::Identity;
pub use startup::Startup;
pub use system_log::SystemLog;
pub use tags::TagDatabase;
pub use thumbnails::Images;
pub use visits::VisitLog;

/// What the process was started for.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Launch {
    /// The activity: the daily check is scheduled and runs.
    Activity,
    /// The download service, restarted by the system: the daily check runs.
    Service,
    /// The daily check worker, which runs the check itself.
    Worker,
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
    /// How downloads are started on a host with a download service.
    pub(crate) starter: Option<Starter>,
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
    /// The file of the state screens keep across launches.
    remembered_file: SharedPreferences,
    /// The history visits of the screens.
    pub visits: VisitLog,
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
    /// The download location the download manager reads.
    pub(crate) moving: Arc<Moving>,
    /// The log of the whole device, where the platform has one.
    pub(crate) system_log: Option<Arc<dyn SystemLog>>,
    /// The package and device facts the log dump lists.
    pub(crate) info: crash::Info,
    /// What the database opens with.
    pub(crate) database_platform: Platform,
    /// The category and the advanced options the search filter keeps.
    pub(crate) remembered: Arc<Remembered>,
    /// The advanced options' search-in flags, which live as long as the
    /// process.
    pub(crate) search_flags: Arc<std::sync::Mutex<i32>>,
    /// The locale of the texts the screens' models say themselves.
    pub(crate) locale: std::sync::Mutex<Locale>,
    /// Counts the times the activity resumed.
    pub(crate) resumes: tokio::sync::watch::Sender<u64>,
    /// The recorded searches; none when the database cannot be opened.
    pub(crate) search_history: Option<Arc<SearchHistory>>,
    events: std::sync::Mutex<Option<Events>>,
    pub(crate) scheduler: Option<Arc<dyn DailyScheduler>>,
    /// Where the event pane of a detail page read is posted.
    pub(crate) notices: Option<Arc<dyn EventNotices>>,
    pub(crate) progress: Arc<Progress>,
    /// The startup tasks, for tests that wait for their end.
    #[cfg(test)]
    background: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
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
        Self::start_with(host, Launch::Activity)
    }

    /// Starts the services on `host` in a process the system started for the
    /// download service: the daily check is not scheduled. Otherwise like
    /// [`Services::start`].
    ///
    /// # Errors
    /// The same as [`Services::start`].
    pub fn start_for_service(host: &dyn Host) -> Result<Self, Error> {
        Self::start_with(host, Launch::Service)
    }

    /// Starts the services on `host` in a process the platform started for the
    /// daily check job: the job exists, so the check is not scheduled again,
    /// and the job runs it, so the startup tasks do not. Otherwise like
    /// [`Services::start`].
    ///
    /// # Errors
    /// The same as [`Services::start`].
    pub fn start_for_job(host: &dyn Host) -> Result<Self, Error> {
        Self::start_with(host, Launch::Worker)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the start order is one sequence of dependent steps"
    )]
    fn start_with(host: &dyn Host, launch: Launch) -> Result<Self, Error> {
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
        let settings = SharedPreferences::deferred(&layout.settings);
        repair::initialize(&settings, environment.country())?;
        let startup = settings.with(Startup::from_preferences)??;
        crash::set_enabled(startup.save_crash_log);

        let mut runtime = Builder::new_multi_thread();
        runtime
            .worker_threads(2)
            .thread_name("ehviewer-background")
            .enable_all();
        #[cfg(target_os = "android")]
        runtime.on_thread_start(android::thread_started);
        let runtime = runtime.build()?;

        let mut config = Config::new(environment.chrome_version.clone());
        config.desktop_site = startup.desktop_site;
        config.routes.clone_from(&environment.routes);
        config.proxy = host.proxy();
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
        let remembered_file = SharedPreferences::deferred(&layout.remembered);
        let remembered = Arc::new(Remembered::new(remembered_file.clone()));
        let search_history = databases::open_search_history(&layout, environment, &clock);
        let daily_check = daily::plan(startup.request_news, startup.request_news_time, &*clock)?;
        let updater = Arc::new(Updater::new(
            engine.clone(),
            host.update_endpoint(),
            update::installed(environment, Build::current()),
            settings.clone(),
        ));

        let target = settings
            .with(|preferences| Target::from_preferences(preferences, &environment.downloads))??;
        let location = match (host.download_location(&target), &target) {
            (Ok(location), _) => location,
            // The start goes on without the directory, so the screens can ask
            // for another location.
            (Err(error), Target::Directory(path)) => {
                log::warn!("download location: {}", error.kind());
                Arc::new(HostLocation::new(path.clone()))
            }
            (Err(error), Target::Tree(_)) => return Err(Error::Location(error.kind())),
        };
        let moving = Arc::new(Moving::new(location));
        let library = Library::open(
            databases::open_database(&layout, environment)?,
            Arc::clone(&moving) as Arc<dyn Location>,
            settings.clone(),
            Arc::new({
                let clock = Arc::clone(&clock);
                move || clock.now_millis()
            }),
        )?;

        let caches = caches::open(&layout, startup.read_cache_mib)?;
        let stored = Arc::new(ehviewer_data::settings::Settings::new(settings.clone()));
        let registry = Arc::new(Registry::new(
            ehviewer_spider::Services {
                engine: engine.clone(),
                downloads: Arc::clone(&library) as Arc<dyn Downloads>,
                image_cache: Arc::new(caches.images),
                info_cache: Arc::new(caches.info),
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
        let starter = host.attach_downloads(&downloads, runtime.handle())?;
        // The list shows the favorite slot its galleries have now.
        let mut favorites = data.favorite_events();
        let listed = Arc::clone(&library);
        runtime.spawn(async move {
            while let Some(status) = favorites.next().await {
                listed.set_favorite_slot(status.gallery_id, status.slot);
            }
        });
        let loaders = Loaders::new(
            Arc::clone(&registry),
            settings.clone(),
            environment.device,
            (environment.app_max_memory, environment.total_memory),
            host.platform_decoder(),
        )
        .spooling_into(environment.cache.clone());
        let thumbs = Arc::new(caches.thumbs);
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
        let notices = host.event_notices();
        let task = runtime.spawn(background::run(background::Job {
            settings: settings.clone(),
            identity,
            session: Arc::clone(&session),
            engine: engine.clone(),
            data: Arc::clone(&data),
            library,
            tags: Arc::clone(&tags),
            layout: layout.clone(),
            progress: Arc::clone(&progress),
            check_events: launch != Launch::Worker,
            notices: notices.clone(),
        }));
        #[cfg(not(test))]
        drop(task);
        let scheduler = host.daily_scheduler();
        if let (Launch::Activity, Some(scheduler)) = (launch, &scheduler)
            && let Err(error) = scheduler.schedule(daily_check.as_ref())
        {
            log::error!("daily check job: {error}");
        }
        Ok(Self {
            visits: VisitLog::new(Arc::clone(&data)),
            remembered_file,
            engine,
            data,
            session,
            registry,
            downloads,
            starter,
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
            moving,
            system_log: host.system_log(),
            info: crash::Info::new(
                environment.package.clone(),
                environment.device_info.clone(),
                (environment.app_max_memory, environment.total_memory),
            ),
            database_platform: environment.database.clone(),
            remembered,
            search_flags: Arc::default(),
            locale: std::sync::Mutex::new(Locale::Base),
            resumes: tokio::sync::watch::channel(0).0,
            search_history,
            events: std::sync::Mutex::new(Some(events)),
            scheduler,
            notices,
            progress,
            #[cfg(test)]
            background: std::sync::Mutex::new(Some(task)),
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
        self.events.locked().take()
    }

    /// Returns once the visits are in the history and the changed settings are
    /// in their files; the application calls it before the system may end the
    /// process. A write that fails is logged.
    pub fn flush(&self) {
        self.visits.wait();
        for file in [&self.settings, &self.remembered_file] {
            if let Err(error) = file.flush() {
                log::error!("preferences write: {error}");
            }
        }
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
        self.flush();
    }
}

#[cfg(test)]
mod tests;
