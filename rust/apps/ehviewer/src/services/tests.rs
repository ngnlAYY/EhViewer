use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ehviewer_data::dawn::Schedule;

use ehviewer_domain::download::DownloadState;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_storage::downloads::{Download, DownloadInfo};
use ehviewer_storage::library::Gallery;

use super::testing::{Reply, Server, closed_origin, routes};
use super::{DailyScheduler, Desktop, Error, Host, Layout, Services};
use ehviewer_net::gallery::GallerySite;
use ehviewer_updater::Endpoint;

/// The desktop platform whose hosts are served by `origin`.
fn desktop(root: &Path, origin: &str) -> Desktop {
    Desktop::new(root).with_routes(routes(origin))
}

/// Services whose hosts are a loopback port nobody listens on, and whose
/// startup tasks have ended.
fn start(root: &Path) -> Result<Services, Error> {
    let services = Services::start(&desktop(root, &closed_origin()))?;
    services.wait_for_background();
    Ok(services)
}

fn layout(root: &Path) -> Layout {
    Layout::of(Desktop::new(root).environment())
}

fn store(root: &Path, entries: &[(&str, Value)]) {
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

fn download(gid: i64, state: i32) -> DownloadInfo {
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

#[test]
fn services_start_in_empty_directories() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    let layout = layout(root.path());
    assert!(layout.database.is_file());
    assert!(layout.image_cache.is_dir());
    assert!(layout.info_cache.is_dir());
    assert!(layout.temp.is_dir());
    assert_eq!(services.downloads.library().items(), [] as [_; 0]);
    assert!(services.downloads.is_idle());
    assert_eq!(services.startup.read_cache_mib, 640);
    assert_eq!(services.loaders.config().prefetch_pages, 5);
    assert!(
        services
            .data
            .settings()
            .gallery_site()
            .is_ok_and(|site| site == ehviewer_net::gallery::GallerySite::Public)
    );
}

#[test]
fn a_second_start_reuses_the_state_of_the_first() {
    let root = tempfile::tempdir().unwrap();
    {
        let services = start(root.path()).unwrap();
        services
            .downloads
            .library()
            .add_label(Some("favourites"))
            .unwrap();
    }
    let services = start(root.path()).unwrap();
    assert!(
        services
            .downloads
            .library()
            .contains_label(Some("favourites"))
    );
}

#[test]
fn a_restart_restores_downloads_and_drops_running_states() {
    let root = tempfile::tempdir().unwrap();
    let first = start(root.path()).unwrap();
    drop(first);
    let mut writer = ehviewer_storage::writer::open(
        &layout(root.path()).database,
        ehviewer_database::schema::Database::Eh,
        &Desktop::new(root.path()).environment().database,
    )
    .unwrap();
    ehviewer_storage::downloads::put_download_info(&mut writer, &download(11, 2)).unwrap();
    ehviewer_storage::downloads::put_download_info(&mut writer, &download(12, 3)).unwrap();
    drop(writer);

    let services = start(root.path()).unwrap();
    let library = services.downloads.library();
    assert_eq!(library.items().len(), 2);
    assert_eq!(library.state(11), DownloadState::None);
    assert_eq!(library.state(12), DownloadState::Finished);
    drop(services);

    let services = start(root.path()).unwrap();
    assert_eq!(services.downloads.library().state(11), DownloadState::None);
}

#[test]
fn a_database_that_cannot_be_opened_is_a_typed_error() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(layout.database.parent().unwrap()).unwrap();
    fs::write(&layout.database, vec![0x5a_u8; 4096]).unwrap();
    let error = start(root.path()).err().unwrap();
    assert!(matches!(error, Error::Database(_)), "{error}");
    assert!(error.to_string().starts_with("database: "));
    assert_eq!(fs::read(&layout.database).unwrap(), vec![0x5a_u8; 4096]);
}

#[test]
fn a_database_path_that_is_a_directory_is_a_directory_error() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(&layout.database).unwrap();
    assert!(matches!(
        start(root.path()).err().unwrap(),
        Error::Directory(_)
    ));
}

#[test]
fn an_unusable_setting_stops_the_start_and_names_its_key() {
    let root = tempfile::tempdir().unwrap();
    store(root.path(), &[("read_cache_size_2", Value::Boolean(true))]);
    let error = start(root.path()).err().unwrap();
    assert!(matches!(error, Error::Setting("read_cache_size_2")));
}

#[test]
fn a_corrupt_settings_file_is_a_settings_error() {
    let root = tempfile::tempdir().unwrap();
    let path = layout(root.path()).settings;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, [0xff_u8; 16]).unwrap();
    assert!(matches!(
        start(root.path()).err().unwrap(),
        Error::Settings(_)
    ));
}

#[test]
fn the_settings_choose_the_caches_the_schedule_and_the_download_directory() {
    let root = tempfile::tempdir().unwrap();
    let downloads = root.path().join("elsewhere");
    store(
        root.path(),
        &[
            ("read_cache_size_2", Value::Integer(1000)),
            ("request_news", Value::Boolean(true)),
            ("request_news_time", Value::Integer(3600)),
            ("image_scheme", Value::String("file".to_owned())),
            (
                "image_path",
                Value::String(downloads.to_string_lossy().into_owned()),
            ),
        ],
    );
    let services = start(root.path()).unwrap();
    assert_eq!(services.startup.read_cache_mib, 1000);
    assert!(downloads.is_dir());
    assert!(!Desktop::new(root.path()).environment().downloads.exists());
}

#[test]
fn an_unreachable_download_location_is_a_location_error() {
    let root = tempfile::tempdir().unwrap();
    store(
        root.path(),
        &[
            ("image_scheme", Value::String("content".to_owned())),
            (
                "image_path",
                Value::String("/tree/primary%3ADownload".to_owned()),
            ),
            (
                "image_authority",
                Value::String("com.android.externalstorage.documents".to_owned()),
            ),
        ],
    );
    assert!(matches!(
        start(root.path()).err().unwrap(),
        Error::Location(std::io::ErrorKind::Unsupported)
    ));
}

#[test]
fn a_cache_directory_that_is_a_file_is_a_cache_error() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(layout.image_cache.parent().unwrap()).unwrap();
    fs::write(&layout.image_cache, b"file").unwrap();
    assert!(matches!(start(root.path()).err().unwrap(), Error::Cache(_)));
}

#[test]
fn the_info_cache_directory_that_is_a_file_is_a_cache_error() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(layout.info_cache.parent().unwrap()).unwrap();
    fs::write(&layout.info_cache, b"file").unwrap();
    assert!(matches!(start(root.path()).err().unwrap(), Error::Cache(_)));
}

#[test]
fn the_scratch_directories_are_emptied_in_the_background() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    let external = layout.external_temp.clone().unwrap();
    for directory in [&layout.temp, &external] {
        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join("left-over"), b"x").unwrap();
    }
    start(root.path()).unwrap();
    for directory in [&layout.temp, &external] {
        assert!(directory.is_dir());
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }
}

#[test]
fn a_scratch_path_that_is_a_file_does_not_stop_the_start() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(layout.temp.parent().unwrap()).unwrap();
    fs::write(&layout.temp, b"file").unwrap();
    assert!(start(root.path()).is_ok());
}

#[test]
fn the_services_return_before_the_background_tasks_end() {
    let root = tempfile::tempdir().unwrap();
    let services = Services::start(&desktop(root.path(), &closed_origin())).unwrap();
    // Whatever the tasks have done so far, the services are usable.
    assert!(services.downloads.is_idle());
    services.wait_for_background();
    assert!(services.initialized());
    // A second wait returns at once.
    services.wait_for_background();
}

#[test]
fn the_repairs_run_before_the_settings_are_read() {
    let root = tempfile::tempdir().unwrap();
    store(
        root.path(),
        &[
            ("use_rust_core", Value::Boolean(true)),
            ("pref_default_orientation_type_key", Value::Integer(40)),
            ("read_cache_size_2", Value::Integer(1000)),
        ],
    );
    let services = start(root.path()).unwrap();
    let preferences = services.settings.read().unwrap();
    assert_eq!(preferences.get("use_rust_core"), None);
    assert_eq!(preferences.get("pref_default_orientation_type_key"), None);
    assert_eq!(services.startup.read_cache_mib, 1000);
}

#[test]
fn the_session_is_restored_in_the_background() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    let preferences = services.settings.read().unwrap();
    assert_eq!(preferences.get("need_sign_in"), Some(&Value::Boolean(true)));
    assert_eq!(
        preferences.get("has_signed_in"),
        Some(&Value::Boolean(false))
    );
}

#[test]
fn the_crash_directory_and_the_saved_pages_are_trimmed_to_ten() {
    let root = tempfile::tempdir().unwrap();
    let crash = layout(root.path()).crash.unwrap();
    fs::create_dir_all(&crash).unwrap();
    for index in 0..14 {
        fs::write(crash.join(format!("crash-{index}.log")), b"x").unwrap();
    }
    start(root.path()).unwrap();
    assert_eq!(fs::read_dir(&crash).unwrap().count(), 10);
    assert!(layout(root.path()).parse_error.unwrap().is_dir());
}

#[test]
fn the_download_directory_is_kept_out_of_media_scans() {
    let root = tempfile::tempdir().unwrap();
    start(root.path()).unwrap();
    let marker = Desktop::new(root.path())
        .environment()
        .downloads
        .join(".nomedia");
    assert!(marker.is_file());
}

#[test]
fn one_settings_file_handle_serves_the_data_the_library_and_the_startup_steps() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    let library = services.downloads.library();
    assert!(!library.settings().unwrap().japanese_title);

    services
        .settings
        .change(|preferences| {
            preferences.set("show_jpn_title".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    assert!(library.settings().unwrap().japanese_title);

    services.data.settings().set_last_dawn_days(19_000).unwrap();
    assert_eq!(
        services.settings.read().unwrap().get("last_dawn_days"),
        Some(&Value::Integer(19_000))
    );
}

#[test]
fn the_crash_log_setting_is_stored_and_applied() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    assert!(services.startup.save_crash_log);
    services.set_save_crash_log(false).unwrap();
    assert_eq!(
        services.settings.read().unwrap().get("save_crash_log"),
        Some(&Value::Boolean(false))
    );
    services.set_save_crash_log(true).unwrap();
}

#[test]
fn the_thumbnail_cache_is_made_beside_the_other_caches() {
    let root = tempfile::tempdir().unwrap();
    start(root.path()).unwrap();
    assert!(layout(root.path()).thumb_cache.is_dir());
}

#[test]
fn a_thumbnail_cache_path_that_is_a_file_is_a_cache_error() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(layout.thumb_cache.parent().unwrap()).unwrap();
    fs::write(&layout.thumb_cache, b"file").unwrap();
    assert!(matches!(start(root.path()).err().unwrap(), Error::Cache(_)));
}

#[test]
fn the_tag_dictionary_is_refreshed_from_the_published_dataset() {
    let root = tempfile::tempdir().unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|target| {
        if target.ends_with("/sha") {
            Reply::ok("one")
        } else if target.ends_with("/db.text.json") {
            Reply::ok(r#"{"data":[{"namespace":"female","data":{"aa":{"name":"hint"}}}]}"#)
        } else {
            Reply::status(404, "")
        }
    }));
    let services = Services::start(&desktop(root.path(), &server.origin())).unwrap();
    services.wait_for_background();
    assert_eq!(
        services.tags.translation("f", "aa").as_deref(),
        Some("hint")
    );
    assert_eq!(services.take_event_notices(), Vec::<String>::new());
}

#[test]
fn the_handle_runs_tasks_of_the_services() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    let task = services.handle().spawn(async { 7 });
    assert_eq!(services.handle().block_on(task).unwrap(), 7);
}

/// A scheduler that records the jobs it is given.
#[derive(Default)]
struct Recorder(Mutex<Vec<Option<Schedule>>>);

impl DailyScheduler for Recorder {
    fn schedule(&self, schedule: Option<&Schedule>) -> Result<(), Error> {
        self.0.lock().unwrap().push(schedule.copied());
        Ok(())
    }
}

/// A scheduler the platform refuses to use.
struct Refusing;

impl DailyScheduler for Refusing {
    fn schedule(&self, _schedule: Option<&Schedule>) -> Result<(), Error> {
        Err(Error::Platform(std::io::ErrorKind::PermissionDenied))
    }
}

/// A desktop platform with a scheduler.
struct Scheduling {
    desktop: Desktop,
    scheduler: Arc<dyn DailyScheduler>,
}

impl Host for Scheduling {
    fn environment(&self) -> &crate::services::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn crate::services::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &crate::services::Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn daily_scheduler(&self) -> Option<Arc<dyn DailyScheduler>> {
        Some(Arc::clone(&self.scheduler))
    }
}

fn scheduling(root: &Path, scheduler: Arc<dyn DailyScheduler>) -> Scheduling {
    Scheduling {
        desktop: desktop(root, &closed_origin()),
        scheduler,
    }
}

#[test]
fn the_daily_check_is_scheduled_in_local_time_when_the_services_start() {
    let root = tempfile::tempdir().unwrap();
    store(
        root.path(),
        &[
            ("request_news", Value::Boolean(true)),
            ("request_news_time", Value::Integer(3600)),
        ],
    );
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    let jobs = recorder.0.lock().unwrap();
    let [Some(job)] = jobs.as_slice() else {
        panic!("one job expected: {jobs:?}");
    };
    assert!(job.initial_delay <= std::time::Duration::from_hours(24));
    assert_eq!(job.period, std::time::Duration::from_hours(24));
}

#[test]
fn a_switched_off_daily_check_cancels_the_job_at_start() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert_eq!(*recorder.0.lock().unwrap(), [None]);
}

#[test]
fn a_process_started_for_a_job_does_not_schedule_it_again() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start_for_job(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert!(recorder.0.lock().unwrap().is_empty());
    services.request_news(true, 7200).unwrap();
    assert_eq!(recorder.0.lock().unwrap().len(), 1);
}

#[test]
fn a_refused_job_does_not_stop_the_services() {
    let root = tempfile::tempdir().unwrap();
    let services = Services::start(&scheduling(root.path(), Arc::new(Refusing))).unwrap();
    services.wait_for_background();
    assert!(matches!(
        services.request_news(true, 60),
        Err(Error::Platform(std::io::ErrorKind::PermissionDenied))
    ));
}

#[test]
fn changing_the_daily_check_stores_the_settings_and_reschedules_or_cancels_the_job() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    services.request_news(true, 3600).unwrap();
    services.request_news(false, 3600).unwrap();
    let jobs = recorder.0.lock().unwrap();
    assert_eq!(jobs.len(), 3);
    assert!(jobs[1].is_some());
    assert_eq!(jobs[2], None);
    let stored = services.settings.read().unwrap();
    assert_eq!(stored.get("request_news"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("request_news_time"), Some(&Value::Integer(3600)));
}

#[test]
fn a_time_outside_one_day_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let recorder = Arc::new(Recorder::default());
    let services = Services::start(&scheduling(root.path(), recorder.clone())).unwrap();
    services.wait_for_background();
    assert!(matches!(
        services.request_news(true, 86_400),
        Err(Error::Setting("request_news_time"))
    ));
    assert_eq!(recorder.0.lock().unwrap().len(), 1);
    assert_eq!(services.settings.read().unwrap().get("request_news"), None);
}

#[test]
fn without_a_scheduler_the_settings_are_stored_alone() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    services.request_news(true, 60).unwrap();
    let stored = services.settings.read().unwrap();
    assert_eq!(stored.get("request_news"), Some(&Value::Boolean(true)));
}

#[test]
fn errors_name_their_step_without_paths() {
    let errors = [
        Error::UserData,
        Error::Platform(std::io::ErrorKind::NotFound),
        Error::PlatformCall {
            step: "environment",
            cause: "java.lang.NoSuchMethodError".to_owned(),
        },
        Error::Directory(std::io::ErrorKind::NotFound),
        Error::Settings(ehviewer_preferences::store::Error::Io(
            std::io::ErrorKind::NotFound,
        )),
        Error::Setting("desktop_site"),
        Error::Http(ehviewer_http::Error::Timeout),
        Error::Database(ehviewer_storage::writer::OpenError::Open),
        Error::Data(ehviewer_data::Error::InvalidInput),
        Error::Location(std::io::ErrorKind::NotFound),
        Error::Cache(std::io::ErrorKind::NotFound),
        Error::Download(ehviewer_download::Error::InvalidInput),
    ];
    let converted = [
        Error::from(ehviewer_preferences::store::Error::Io(
            std::io::ErrorKind::NotFound,
        )),
        Error::from(ehviewer_http::Error::Timeout),
        Error::from(ehviewer_storage::writer::OpenError::Open),
        Error::from(ehviewer_data::Error::InvalidInput),
        Error::from(ehviewer_download::Error::InvalidInput),
    ];
    assert_eq!(
        converted.map(|error| error.to_string()),
        [&errors[4], &errors[6], &errors[7], &errors[8], &errors[11]].map(ToString::to_string)
    );
    for error in errors {
        let text = error.to_string();
        assert!(!text.is_empty() && !text.contains("/tmp"), "{text}");
    }
}

/// A desktop platform whose releases are served from `api`.
struct Releases {
    desktop: Desktop,
    api: String,
}

impl Host for Releases {
    fn environment(&self) -> &super::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> std::sync::Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> std::sync::Arc<dyn super::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> std::sync::Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &super::Target,
    ) -> std::io::Result<std::sync::Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn update_endpoint(&self) -> Endpoint {
        Endpoint::at(&self.api)
    }
}

#[test]
fn the_updater_checks_the_host_endpoint_and_stores_the_check_in_the_shared_settings() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|target| {
        if target == "/package.apk" {
            Reply::ok("not a package")
        } else if target == "/repos/owner/name/releases/latest" {
            Reply::ok(
                r#"{"tag_name":"99.0.0","body":"Notes","html_url":"","assets":[{"name":"a.apk","url":"https://dl/a"}]}"#,
            )
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let host = Releases {
        desktop: Desktop::new(root.path()),
        api: format!("{}/repos/owner/name", server.origin()),
    };
    let services = Services::start(&host).unwrap();
    services.wait_for_background();
    services
        .settings
        .change(|preferences| {
            preferences.set("ci_update_channel".to_owned(), Value::Boolean(false));
        })
        .unwrap();
    let found = runtime
        .block_on(services.updater.check(true))
        .unwrap()
        .unwrap();
    assert_eq!(found.version, "99.0.0");
    assert_eq!(found.download_link, "https://dl/a");
    let package = ehviewer_updater::Release {
        version: found.version.clone(),
        changelog: String::new(),
        download_link: format!("{}/package.apk", server.origin()),
    };
    let refused = runtime.block_on(services.updater.download(
        &package,
        &services.layout.update_package,
        |_| {},
    ));
    assert!(refused.is_err());
    assert!(!services.layout.update_package.exists());
    let stored = services.settings.read().unwrap();
    assert!(matches!(
        stored.get("last_update_time"),
        Some(Value::Long(seconds)) if *seconds > 1_700_000_000
    ));
    assert_eq!(
        services.layout.update_package,
        layout(root.path()).temp.join("update.apk")
    );
}

/// A desktop platform whose effects are a recorder.
struct Effecting {
    desktop: Desktop,
    recorder: Mutex<Option<Arc<ehviewer_effects::recorder::Recorder>>>,
}

impl Host for Effecting {
    fn environment(&self) -> &super::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn super::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &super::Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn effects(
        &self,
        sink: ehviewer_effects::event::Sink,
    ) -> Arc<dyn ehviewer_effects::port::Effects> {
        let recorder = Arc::new(ehviewer_effects::recorder::Recorder::new(sink));
        *self.recorder.lock().unwrap() = Some(Arc::clone(&recorder));
        recorder
    }
}

#[test]
fn the_host_supplies_the_effects_and_their_answers_arrive_as_events() {
    use ehviewer_effects::event::Event;
    use ehviewer_effects::port::Outcome;
    use ehviewer_effects::request::{Permission, Request};

    let root = tempfile::tempdir().unwrap();
    let host = Effecting {
        desktop: desktop(root.path(), &closed_origin()),
        recorder: Mutex::new(None),
    };
    let services = Services::start(&host).unwrap();
    services.wait_for_background();
    let recorder = host.recorder.lock().unwrap().clone().unwrap();
    recorder.grant(Permission::Notifications);

    let Ok(Outcome::Started(ticket)) = services
        .effects
        .perform(Request::RequestPermission(Permission::Notifications))
    else {
        panic!("the permission request waits for an answer");
    };
    let mut events = services.take_events().expect("the events of the services");
    assert_eq!(
        events.try_recv(),
        Some(Event::PermissionAnswered {
            ticket,
            granted: true
        })
    );
    assert!(services.take_events().is_none());
    assert_eq!(
        recorder.requests(),
        vec![Request::RequestPermission(Permission::Notifications)]
    );
}

#[test]
fn the_desktop_host_opens_and_copies_only() {
    use ehviewer_effects::port::{Error as EffectError, Outcome};
    use ehviewer_effects::request::Request;

    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    assert_eq!(
        services.effects.perform(Request::OpenUrl(String::new())),
        Ok(Outcome::Done)
    );
    assert_eq!(
        services.effects.perform(Request::PickDirectory),
        Err(EffectError::Unsupported)
    );
}

#[test]
fn a_host_without_effects_refuses_every_request() {
    use ehviewer_effects::port::Error as EffectError;
    use ehviewer_effects::request::Request;

    let (sink, _events) = ehviewer_effects::event::channel();
    let releases = Releases {
        desktop: desktop(tempfile::tempdir().unwrap().path(), &closed_origin()),
        api: String::new(),
    };
    assert_eq!(
        releases.effects(sink).perform(Request::PickImage),
        Err(EffectError::Unsupported)
    );
}

/// A desktop platform with a `WebView` for the sign-in page.
struct Paged {
    desktop: Desktop,
}

struct Pages;

impl ehviewer_screens::env::WebPages for Pages {
    fn open(&self, _events: ehviewer_screens::env::Sink) -> Option<ehviewer_screens::env::WebPage> {
        None
    }
}

impl Host for Paged {
    fn environment(&self) -> &super::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn super::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &super::Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn web_pages(&self) -> Option<Arc<dyn ehviewer_screens::env::WebPages>> {
        Some(Arc::new(Pages))
    }
}

#[test]
fn the_host_supplies_the_sign_in_page() {
    let root = tempfile::tempdir().unwrap();
    let plain = start(root.path()).unwrap();
    assert!(plain.web_pages.is_none());

    let other = tempfile::tempdir().unwrap();
    let services = Services::start(&Paged {
        desktop: desktop(other.path(), &closed_origin()),
    })
    .unwrap();
    assert!(services.web_pages.is_some());
}

const USER_CONFIG: &str =
    include_str!("../../../../crates/ehviewer-net/test_data/user_config.html");

/// Services signed in over a server that serves the settings page.
fn signed_in(origin: &str, root: &Path) -> Services {
    let services = Services::start(&desktop(root, origin)).unwrap();
    services.wait_for_background();
    services
        .settings
        .change(|preferences| preferences.set("has_signed_in".to_owned(), Value::Boolean(true)))
        .unwrap();
    services
}

/// How many times the settings page was read, not counting the startup tasks.
fn settings_requests(server: &Server) -> usize {
    server
        .targets()
        .iter()
        .filter(|target| *target == "/uconfig.php")
        .count()
}

fn settings_server(runtime: &tokio::runtime::Runtime, page: &'static str) -> Server {
    runtime.block_on(Server::start(move |target| {
        if target == "/uconfig.php" {
            Reply::ok(page)
        } else {
            Reply::status(404, "")
        }
    }))
}

#[test]
fn a_site_change_while_signed_in_reads_the_settings_page_of_the_new_site() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = settings_server(&runtime, USER_CONFIG);
    let root = tempfile::tempdir().unwrap();
    let services = signed_in(&server.origin(), root.path());

    let changed = services
        .handle()
        .block_on(services.set_gallery_site(GallerySite::ExHentai));

    assert!(changed.is_ok());
    assert_eq!(settings_requests(&server), 1);
    assert_eq!(
        services.settings.read().unwrap().get("gallery_site_2"),
        Some(&Value::Integer(1))
    );
}

#[test]
fn a_site_change_without_an_account_or_without_a_change_makes_no_request() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = settings_server(&runtime, USER_CONFIG);
    let root = tempfile::tempdir().unwrap();
    let services = Services::start(&desktop(root.path(), &server.origin())).unwrap();
    services.wait_for_background();
    let handle = services.handle();

    handle
        .block_on(services.set_gallery_site(GallerySite::ExHentai))
        .unwrap();
    services
        .settings
        .change(|preferences| preferences.set("has_signed_in".to_owned(), Value::Boolean(true)))
        .unwrap();
    handle
        .block_on(services.set_gallery_site(GallerySite::ExHentai))
        .unwrap();

    assert_eq!(settings_requests(&server), 0);
}

#[test]
fn a_failed_settings_page_is_logged_and_the_site_stays_changed() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = settings_server(&runtime, "<html></html>");
    let root = tempfile::tempdir().unwrap();
    let services = signed_in(&server.origin(), root.path());

    let changed = services
        .handle()
        .block_on(services.set_gallery_site(GallerySite::ExHentai));

    assert!(changed.is_ok());
    assert_eq!(
        services.settings.read().unwrap().get("gallery_site_2"),
        Some(&Value::Integer(1))
    );
}

#[test]
fn an_unreadable_settings_file_is_a_data_error_of_the_site_change() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    fs::write(&services.layout.settings, [0xff_u8; 8]).unwrap();

    let changed = services
        .handle()
        .block_on(services.set_gallery_site(GallerySite::ExHentai));

    assert!(matches!(changed, Err(Error::Data(_))));
}

#[test]
fn an_unreadable_settings_file_fails_the_changes_that_store_settings() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    fs::write(&services.layout.settings, [0xff_u8; 8]).unwrap();

    assert!(matches!(
        services.request_news(false, 3600),
        Err(Error::Settings(_))
    ));
    assert!(matches!(
        services.set_save_crash_log(true),
        Err(Error::Settings(_))
    ));
}

#[test]
fn a_flag_of_another_type_fails_the_site_change_after_the_site_is_stored() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    services
        .settings
        .change(|preferences| preferences.set("has_signed_in".to_owned(), Value::Integer(1)))
        .unwrap();

    let changed = services
        .handle()
        .block_on(services.set_gallery_site(GallerySite::ExHentai));

    assert!(matches!(changed, Err(Error::Data(_))));
    assert_eq!(
        services.settings.read().unwrap().get("gallery_site_2"),
        Some(&Value::Integer(1))
    );
}
