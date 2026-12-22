use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ehviewer_domain::settings::catalog;
use ehviewer_download::{HostLocation, Location};
use ehviewer_effects::event::Sink;
use ehviewer_effects::port::Effects;
use ehviewer_effects::recorder::Recorder;
use ehviewer_effects::request::Uri;
use ehviewer_i18n::Locale;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Configuration, Env, Offer};
use ehviewer_updater::Endpoint;
use url::Url;

use crate::services::tags::Source;
use crate::services::testing::{Reply, Server, closed_origin, routes};
use crate::services::{
    Desktop, FileLocations, Host, Locations, Services, SystemLog, TagDatabase, Target,
};

mod apk;
mod host;

/// Chooses the trees and directories the test names; a tree is the directory
/// `tree_root`, unless its address ends with `unreachable`.
struct Granting {
    released: Mutex<u32>,
    tree_root: PathBuf,
}

impl Locations for Granting {
    fn choose_tree(&self, tree: &str) -> io::Result<Target> {
        if tree.starts_with("content://") {
            Ok(Target::Tree(tree.to_owned()))
        } else {
            Err(io::Error::from(io::ErrorKind::InvalidInput))
        }
    }

    fn choose_directory(&self, path: &Path) -> io::Result<Target> {
        Ok(Target::Directory(path.to_owned()))
    }

    fn release_trees(&self) -> io::Result<()> {
        *self.released.lock().unwrap() += 1;
        Ok(())
    }

    fn reach(&self, target: &Target) -> io::Result<Arc<dyn Location>> {
        match target {
            Target::Tree(uri) if uri.ends_with("unreachable") => {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            }
            Target::Tree(_) => Ok(Arc::new(HostLocation::new(&self.tree_root))),
            Target::Directory(_) => FileLocations.reach(target),
        }
    }

    fn shown(&self, target: &Target) -> String {
        match target {
            Target::Tree(uri) => format!("tree {uri}"),
            Target::Directory(_) => FileLocations.shown(target),
        }
    }
}

/// The text a fake device log writes.
struct DeviceLog;

impl SystemLog for DeviceLog {
    fn dump(&self, out: &mut dyn io::Write) -> io::Result<()> {
        out.write_all(b"LOGLINE\n")
    }
}

/// A desktop platform whose releases come from `api` and whose locations are
/// `Granting`.
struct Platform {
    desktop: Desktop,
    api: String,
    locations: Arc<Granting>,
    recorder: Mutex<Option<Arc<Recorder>>>,
}

impl Host for Platform {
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
        target: &Target,
    ) -> io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn update_endpoint(&self) -> Endpoint {
        Endpoint::at(&self.api)
    }

    fn locations(&self) -> Arc<dyn Locations> {
        self.locations.clone()
    }

    fn system_log(&self) -> Option<Arc<dyn SystemLog>> {
        Some(Arc::new(DeviceLog))
    }

    fn effects(&self, sink: Sink) -> Arc<dyn Effects> {
        let recorder = Arc::new(Recorder::new(sink));
        *self.recorder.lock().unwrap() = Some(Arc::clone(&recorder));
        recorder
    }
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/ehviewer-net/test_data")
        .join(name);
    fs::read_to_string(path).unwrap()
}

struct Fixture {
    runtime: tokio::runtime::Runtime,
    server: Server,
    _root: tempfile::TempDir,
    services: Services,
    locations: Arc<Granting>,
    recorder: Arc<Recorder>,
    tree_root: PathBuf,
}

impl Fixture {
    fn config(&self) -> Arc<dyn Configuration> {
        Env::configuration(&self.services)
    }
}

fn start() -> Fixture {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        if target.starts_with("/favorites.php") {
            Reply::ok(fixture("gallery_favorites.html"))
        } else if target == "/api.php" {
            Reply::ok(fixture("gallery_metadata.json"))
        } else if target == "/valid.apk" {
            Reply::ok(apk::apk(crate::services::layout::APPLICATION_ID))
        } else if target == "/package.apk" {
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
    let tree_root = root.path().join("granted-tree");
    fs::create_dir_all(&tree_root).unwrap();
    let locations = Arc::new(Granting {
        released: Mutex::default(),
        tree_root: tree_root.clone(),
    });
    let platform = Platform {
        desktop: Desktop::new(root.path()).with_routes(routes(&server.origin())),
        api: format!("{}/repos/owner/name", server.origin()),
        locations: locations.clone(),
        recorder: Mutex::default(),
    };
    let services = Services::start(&platform).unwrap();
    services.wait_for_background();
    Fixture {
        runtime,
        server,
        _root: root,
        services,
        locations,
        recorder: platform.recorder.lock().unwrap().take().unwrap(),
        tree_root,
    }
}

#[test]
fn settings_read_their_stored_value_or_their_default() {
    let fixture = start();
    let config = fixture.config();
    assert!(config.flag(catalog::HARMONIZE_CATEGORY_COLOR));
    assert!(!config.flag(catalog::BLACK_DARK_THEME));
    assert_eq!(config.number(catalog::READ_CACHE_SIZE), 640);
    assert_eq!(config.number(catalog::DISPLAY_NAME), 0);
    assert_eq!(config.text(catalog::DISPLAY_NAME), None);

    config.set_flag(catalog::BLACK_DARK_THEME, true).unwrap();
    config.set_number(catalog::READ_CACHE_SIZE, 1280).unwrap();
    fixture
        .services
        .settings
        .change(|preferences| {
            preferences.set("display_name".to_owned(), Value::String("Name".to_owned()));
            preferences.set("security".to_owned(), Value::Integer(3));
        })
        .unwrap();
    assert!(config.flag(catalog::BLACK_DARK_THEME));
    assert_eq!(config.number(catalog::READ_CACHE_SIZE), 1280);
    assert_eq!(config.text(catalog::DISPLAY_NAME).as_deref(), Some("Name"));
    // A stored value of another type reads as the default.
    fixture
        .services
        .settings
        .change(|preferences| {
            preferences.set(catalog::SAVE_CRASH_LOG.key.to_owned(), Value::Integer(0));
        })
        .unwrap();
    assert!(config.flag(catalog::SAVE_CRASH_LOG));
    assert_eq!(config.number(catalog::SAVE_CRASH_LOG), 0);

    // The update channel is the updater's setting.
    config.set_flag(catalog::CI_UPDATE_CHANNEL, true).unwrap();
    assert!(config.flag(catalog::CI_UPDATE_CHANNEL));
    assert!(fixture.services.updater.settings().ci_channel().unwrap());
}

#[test]
fn the_identity_cookies_are_listed_and_the_restricted_hosts_cookie_clears() {
    let fixture = start();
    let config = fixture.config();
    assert!(!config.signed_in());
    assert_eq!(config.identity_cookies(), [] as [_; 0]);
    assert!(!config.has_igneous());

    let jar = fixture.services.engine.jar();
    let public = Url::parse("https://e-hentai.org").unwrap();
    let restricted = Url::parse("https://exhentai.org").unwrap();
    for cookie in [
        "ipb_member_id=12; Domain=e-hentai.org; Path=/",
        "ipb_pass_hash=secret; Domain=e-hentai.org; Path=/",
    ] {
        jar.store(&public, cookie);
    }
    jar.store(&restricted, "igneous=value; Domain=exhentai.org; Path=/");
    assert_eq!(
        config.identity_cookies(),
        [
            ("ipb_member_id".to_owned(), "12".to_owned()),
            ("ipb_pass_hash".to_owned(), "secret".to_owned()),
            ("igneous".to_owned(), "value".to_owned()),
        ]
    );
    assert!(config.has_igneous());
    config.clear_igneous();
    assert!(!config.has_igneous());
}

#[test]
fn account_and_site_changes_run_through_the_services() {
    let fixture = start();
    let config = fixture.config();
    fixture
        .runtime
        .block_on(config.set_gallery_site(1))
        .unwrap();
    assert_eq!(config.number(catalog::GALLERY_SITE), 1);
    fixture
        .runtime
        .block_on(config.set_gallery_site(0))
        .unwrap();
    assert_eq!(config.number(catalog::GALLERY_SITE), 0);
    config.request_news(true, 3600).unwrap();
    assert!(config.flag(catalog::REQUEST_NEWS));
    assert_eq!(config.number(catalog::REQUEST_NEWS_TIME), 3600);
    assert!(config.request_news(true, -5).is_err());
    config.set_save_crash_log(false).unwrap();
    assert!(!config.flag(catalog::SAVE_CRASH_LOG));
    config.set_save_crash_log(true).unwrap();
    fixture.runtime.block_on(config.sign_out()).unwrap();
    fixture
        .runtime
        .block_on(config.clear_search_history())
        .unwrap();
    assert_eq!(config.favorite_names()[3], "Favorites 3");
    assert!(!config.tags_translatable());
    let languages = config.languages();
    assert_eq!(languages.len(), Locale::ALL.len());
    assert_eq!(languages[0], "en-US");
    assert_eq!(languages[11], "zh-TW");
    assert_eq!(config.file_stamp().len(), "2026-01-01-00-00-00-000".len());
}

#[test]
fn a_chinese_language_offers_tag_translations_before_a_dictionary_is_loaded() {
    let fixture = start();
    fixture.services.tags.follow_locale(Locale::ZhCn);
    assert!(fixture.config().tags_translatable());
    assert!(!fixture.services.tags.translatable());
}

#[test]
fn switching_tag_translations_on_fetches_the_dictionary() {
    let mut fixture = start();
    let dictionary =
        fixture
            .runtime
            .block_on(Server::start(|request| match request.target.as_str() {
                "/sha" => Reply::ok("one"),
                "/data" => Reply::ok(r#"{"data":[]}"#),
                _ => Reply::status(404, ""),
            }));
    let origin = dictionary.origin();
    let directory = tempfile::tempdir().unwrap();
    let tags = Arc::new(TagDatabase::new(
        directory.path(),
        Source {
            checksum_file: "tags.sha1".to_owned(),
            checksum_url: format!("{origin}/sha"),
            data_file: "tags.json".to_owned(),
            data_url: format!("{origin}/data"),
            max_bytes: 1024,
            idle_limit: Duration::from_secs(10),
        },
    ));
    fixture.services.tags = Arc::clone(&tags);
    let config = fixture.config();
    let mut loads = tags.loads();

    config
        .set_flag(catalog::SHOW_TAG_TRANSLATIONS, false)
        .unwrap();
    assert!(!tags.initialized());
    config
        .set_flag(catalog::SHOW_TAG_TRANSLATIONS, true)
        .unwrap();
    fixture
        .runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(10), loads.changed()).await })
        .unwrap()
        .unwrap();
    assert!(tags.initialized());
}

#[test]
fn the_build_and_the_update_steps_use_the_updater() {
    let fixture = start();
    let config = fixture.config();
    let build = config.build();
    assert_eq!(
        build.repository,
        env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/")
    );
    assert_ne!(build.version_name, "");
    fixture
        .services
        .settings
        .change(|preferences| {
            preferences.set("ci_update_channel".to_owned(), Value::Boolean(false));
        })
        .unwrap();

    let offer = fixture
        .runtime
        .block_on(config.check_update(true))
        .unwrap()
        .unwrap();
    assert_eq!(offer.version, "99.0.0");
    assert_eq!(offer.link, "https://dl/a");
    let refused = fixture.runtime.block_on(config.download_update(Offer {
        link: format!("{}/package.apk", fixture.server.origin()),
        ..offer
    }));
    assert!(refused.is_err());

    assert!(fixture.runtime.block_on(config.download_location_valid()));
    // Trigger install_update Denied path and resumed() with installable false.
    let install_task = config.install_update();
    config.resumed();
    assert!(fixture.runtime.block_on(install_task).is_err());
}

#[test]
fn the_favorites_backup_loads_a_page_and_stores_its_galleries() {
    let fixture = start();
    let backup = fixture.config().favorites_backup();
    let stored = fixture.runtime.block_on(backup.store());
    assert!(stored.is_err());

    let page = fixture.runtime.block_on(backup.load(false)).unwrap();
    assert!(page.count > 0);
    assert_eq!(page.counts.len(), 10);
    fixture.runtime.block_on(backup.store()).unwrap();
    let next = fixture.runtime.block_on(backup.load(true));
    assert!(next.is_ok());
}

#[test]
fn a_backup_without_a_site_fails() {
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&closed_origin()))).unwrap();
    services.wait_for_background();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let backup = Env::configuration(&services).favorites_backup();
    assert!(runtime.block_on(backup.load(false)).is_err());
}

#[test]
fn the_download_location_is_chosen_and_stored() {
    let fixture = start();
    let config = fixture.config();
    let default = fixture.services.default_downloads.clone();
    assert_eq!(config.shown_location(), default.display().to_string());
    assert_eq!(config.old_platform(), fixture.services.sdk < 29);

    // The services keep a media marker in the default directory, so it stays;
    // a missing one is not kept; an empty one is removed.
    assert!(config.clear_default_directory().kept);
    assert!(config.clear_default_directory().at_default);
    fs::remove_dir_all(&default).unwrap();
    assert!(!config.clear_default_directory().kept);
    fs::create_dir_all(&default).unwrap();
    assert!(!config.clear_default_directory().kept);
    assert!(!default.exists());
    fs::create_dir_all(&default).unwrap();
    fs::write(default.join("file"), "x").unwrap();
    assert!(config.clear_default_directory().kept);

    fixture
        .runtime
        .block_on(config.use_tree(Uri::new("content://tree/1")))
        .unwrap();
    assert_eq!(config.shown_location(), "tree content://tree/1");
    assert!(!config.clear_default_directory().at_default);
    let refused = fixture
        .runtime
        .block_on(config.use_tree(Uri::new("file:///tree")));
    assert!(refused.is_err());
    assert_eq!(config.shown_location(), "tree content://tree/1");

    config.release_permissions();
    assert_eq!(*fixture.locations.released.lock().unwrap(), 1);
    fixture.runtime.block_on(config.use_default_directory());
    assert_eq!(config.shown_location(), default.display().to_string());

    fixture
        .runtime
        .block_on(config.use_app_directory())
        .unwrap();
    assert_eq!(config.shown_location(), default.display().to_string());
}

fn target_roundtrip(path: PathBuf) {
    let mut preferences = ehviewer_preferences::preferences::Preferences::default();
    Target::Directory(path.clone()).store(&mut preferences);
    let read = Target::from_preferences(&preferences, Path::new("/other")).unwrap();
    assert_eq!(read, Target::Directory(path));
    Target::reset(&mut preferences);
    assert_eq!(
        Target::from_preferences(&preferences, Path::new("/other")).unwrap(),
        Target::Directory(PathBuf::from("/other"))
    );
}

#[test]
fn a_location_is_stored_as_the_parts_of_its_uri() {
    target_roundtrip(PathBuf::from("/storage/emulated/0/EhViewer"));
    let mut preferences = ehviewer_preferences::preferences::Preferences::default();
    let tree = "content://com.android.externalstorage.documents/tree/primary%3ADownload";
    Target::Tree(tree.to_owned()).store(&mut preferences);
    assert_eq!(
        Target::from_preferences(&preferences, Path::new("/other")).unwrap(),
        Target::Tree(tree.to_owned())
    );
    // A relative path or an address that is not one stores nothing.
    Target::Directory(PathBuf::from("relative")).store(&mut preferences);
    Target::Tree("not a uri".to_owned()).store(&mut preferences);
    assert_eq!(preferences.len(), 0);
}

/// Waits for the blocking task that sets or removes a marker.
fn marker_becomes(marker: &Path, present: bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while marker.exists() != present {
        assert!(Instant::now() < deadline, "{}", marker.display());
        std::thread::yield_now();
    }
}

#[test]
fn the_media_scan_switch_and_a_new_location_set_the_marker_at_once() {
    let fixture = start();
    let config = fixture.config();
    let default = fixture.services.default_downloads.join(".nomedia");
    config.set_flag(catalog::MEDIA_SCAN, false).unwrap();
    marker_becomes(&default, true);
    config.set_flag(catalog::MEDIA_SCAN, true).unwrap();
    marker_becomes(&default, false);

    config.set_flag(catalog::MEDIA_SCAN, false).unwrap();
    marker_becomes(&default, true);
    fixture
        .runtime
        .block_on(config.use_tree(Uri::new("content://tree/1")))
        .unwrap();
    let tree = fixture.tree_root.join(".nomedia");
    assert!(tree.exists());
    fs::remove_file(&default).unwrap();
    fixture.runtime.block_on(config.use_default_directory());
    assert!(default.exists());
}
