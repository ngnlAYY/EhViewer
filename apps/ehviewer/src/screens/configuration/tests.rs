use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ehviewer_domain::settings::catalog;
use ehviewer_effects::request::Uri;
use ehviewer_i18n::Locale;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Configuration, Env, Offer};
use ehviewer_updater::Endpoint;
use url::Url;

use crate::services::testing::{Reply, Server, closed_origin, routes};
use crate::services::{Desktop, Host, Locations, Services, Target};

/// Chooses the trees and directories the test names.
#[derive(Default)]
struct Granting {
    released: Mutex<u32>,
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
}

/// A desktop platform whose releases come from `api` and whose locations are
/// `Granting`.
struct Platform {
    desktop: Desktop,
    api: String,
    locations: Arc<Granting>,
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
}

impl Fixture {
    fn config(&self) -> Arc<dyn Configuration> {
        Env::configuration(&self.services)
    }
}

fn start() -> Fixture {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|target| {
        if target.starts_with("/favorites.php") {
            Reply::ok(fixture("gallery_favorites.html"))
        } else if target == "/api.php" {
            Reply::ok(fixture("gallery_metadata.json"))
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
    let locations = Arc::new(Granting::default());
    let platform = Platform {
        desktop: Desktop::new(root.path()).with_routes(routes(&server.origin())),
        api: format!("{}/repos/owner/name", server.origin()),
        locations: locations.clone(),
    };
    let services = Services::start(&platform).unwrap();
    services.wait_for_background();
    Fixture {
        runtime,
        server,
        _root: root,
        services,
        locations,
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
    assert!(config.identity_cookies().is_empty());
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
fn the_steps_without_a_service_say_so() {
    let fixture = start();
    let config = fixture.config();
    let document = || Uri::new("content://doc");
    for work in [
        config.dump_log(document()),
        config.export_database(document()),
        config.import_database(document()),
        config.backup_database(),
        config.install_update(),
    ] {
        let failure = fixture.runtime.block_on(work).unwrap_err();
        assert!(
            failure
                .message()
                .ends_with("is not available in this build")
        );
    }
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
    assert!(!build.version_name.is_empty());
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
    assert_eq!(config.shown_location(), "content://tree/1");
    assert!(!config.clear_default_directory().at_default);
    let refused = fixture
        .runtime
        .block_on(config.use_tree(Uri::new("file:///tree")));
    assert!(refused.is_err());
    assert_eq!(config.shown_location(), "content://tree/1");

    config.release_permissions();
    assert_eq!(*fixture.locations.released.lock().unwrap(), 1);
    config.use_default_directory();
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
