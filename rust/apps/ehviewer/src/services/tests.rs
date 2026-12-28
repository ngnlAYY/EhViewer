use std::fs;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_download::Event;
use ehviewer_http::TrustStore;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_spider::Downloads;
use ehviewer_storage::downloads::DownloadInfo;

use super::testing::{
    TestHost, closed_origin, desktop, download, layout, start, start_listing, store,
};
use super::{Desktop, Error, Host, Services, transport_config};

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
    assert_eq!(services.loaders.config().prefetch_pages, 5);
    assert!(
        services
            .data
            .settings()
            .gallery_site()
            .is_ok_and(|site| site == ehviewer_net::gallery::GallerySite::Public)
    );
}

#[derive(Debug)]
struct NoRoots;

impl TrustStore for NoRoots {
    fn certificates(&self, _wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String> {
        unreachable!("no connection is made")
    }
}

#[test]
fn the_transport_checks_against_the_trust_store_of_the_host() {
    let root = tempfile::tempdir().unwrap();
    let trust_store: Arc<dyn TrustStore> = Arc::new(NoRoots);
    let mut host = TestHost::new(Desktop::new(root.path()));
    assert!(transport_config(&host, false).trust_store.is_none());
    host.trust_store = Some(Arc::clone(&trust_store));
    let given = transport_config(&host, false).trust_store.unwrap();
    assert!(Arc::ptr_eq(&given, &trust_store));
}

#[test]
fn the_downloads_see_the_stored_pages_of_the_followed_earlier_version() {
    let root = tempfile::tempdir().unwrap();
    let earlier = DownloadInfo {
        dirname: Some("1-gallery".to_owned()),
        ..download(1, 3)
    };
    let services = start_listing(root.path(), &closed_origin(), &[earlier]);
    let directory = desktop(root.path(), &closed_origin())
        .environment()
        .downloads
        .join("1-gallery");
    let info = SpiderInfo {
        gid: 1,
        token: download(1, 3).gallery.token,
        pages: 12,
        p_token_map: std::collections::BTreeMap::from([(0, "00000000ab".to_owned())]),
        preview_per_page: -1,
    };
    fs::write(directory.join(".ehviewer"), info.to_cbor()).unwrap();
    let newer = GalleryItemSummary::sample(2);
    let library = services.downloads.library();
    assert!(library.earlier_pages(&newer).is_none());
    services.versions.follow(1, 2);
    let pages = library.earlier_pages(&newer).unwrap();
    assert_eq!(pages.find("00000000ab").len(), 1);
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
    let labels = services.downloads.library().labels();
    assert!(labels.iter().any(|label| label.label == "favourites"));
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
    ehviewer_storage::downloads::put_download_info_keeping_favorite(&mut writer, &download(11, 2))
        .unwrap();
    ehviewer_storage::downloads::put_download_info_keeping_favorite(&mut writer, &download(12, 3))
        .unwrap();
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
fn the_settings_choose_the_download_directory() {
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
    let _services = start(root.path()).unwrap();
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
fn a_download_directory_that_cannot_be_created_does_not_stop_the_start() {
    let root = tempfile::tempdir().unwrap();
    let blocker = root.path().join("blocker");
    fs::write(&blocker, b"file").unwrap();
    store(
        root.path(),
        &[
            ("image_scheme", Value::String("file".to_owned())),
            (
                "image_path",
                Value::String(blocker.join("download").to_string_lossy().into_owned()),
            ),
        ],
    );
    let services = start(root.path()).unwrap();
    assert!(
        services
            .downloads
            .library()
            .location()
            .root()
            .unwrap()
            .is_none()
    );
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
fn the_services_return_before_the_background_tasks_end() {
    let root = tempfile::tempdir().unwrap();
    let services = Services::start(&desktop(root.path(), &closed_origin())).unwrap();
    // Whatever the tasks have done so far, the services are usable.
    assert!(services.downloads.is_idle());
    services.wait_for_background();
    assert!(ehviewer_screens::env::Env::downloads(&services).initialized());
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
    let preferences = services.settings.with(Clone::clone).unwrap();
    assert_eq!(preferences.get("use_rust_core"), None);
    assert_eq!(preferences.get("pref_default_orientation_type_key"), None);
    assert_eq!(
        preferences.get("read_cache_size_2"),
        Some(&Value::Integer(1000))
    );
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
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("last_dawn_days"),
        Some(&Value::Integer(19_000))
    );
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
fn the_handle_runs_tasks_of_the_services() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    let task = services.handle().spawn(async { 7 });
    assert_eq!(services.handle().block_on(task).unwrap(), 7);
}

#[test]
fn a_settings_write_that_fails_at_a_flush_is_kept_for_the_next_one() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    services.flush();
    let path = layout(root.path()).settings;
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    services
        .settings
        .change(|preferences| preferences.set("kept".to_owned(), Value::Boolean(true)))
        .unwrap();
    services.flush();
    assert!(path.is_dir());

    fs::remove_dir(&path).unwrap();
    services.flush();
    let written = PreferencesFile::new(&path).read().unwrap().clone();
    assert_eq!(written.get("kept"), Some(&Value::Boolean(true)));
}

#[test]
fn errors_name_their_step_without_paths() {
    let errors = [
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
        [&errors[3], &errors[5], &errors[6], &errors[7], &errors[10]].map(ToString::to_string)
    );
    for error in errors {
        let text = error.to_string();
        assert!(!text.is_empty() && !text.contains("/tmp"), "{text}");
    }
}

#[test]
fn a_favorite_change_reaches_the_download_list() {
    let root = tempfile::tempdir().unwrap();
    drop(start(root.path()).unwrap());
    let mut writer = ehviewer_storage::writer::open(
        &layout(root.path()).database,
        ehviewer_database::schema::Database::Eh,
        &Desktop::new(root.path()).environment().database,
    )
    .unwrap();
    ehviewer_storage::downloads::put_download_info_keeping_favorite(&mut writer, &download(11, 3))
        .unwrap();
    drop(writer);
    let services = start(root.path()).unwrap();
    let library = services.downloads.library();
    let mut events = library.subscribe();
    let mut gallery = library.item(11).unwrap().summary();

    let runtime = services.handle();
    runtime
        .block_on(services.data.modify_favorite(&mut gallery, -1, ""))
        .unwrap();
    let changed = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(10), events.recv()).await
    });
    assert!(matches!(changed, Ok(Some(Event::Changed(item))) if item.gallery.favorite_slot == -1));
}
