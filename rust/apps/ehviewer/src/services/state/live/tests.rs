use std::sync::Arc;

use ehviewer_data::settings::Settings;
use ehviewer_database::schema::Database;
use ehviewer_download::{HostLocation, Library};
use ehviewer_http::{CookieJar, MemoryJar};
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::writer::{self, JournalMode, Platform};
use std::time::Duration;

use super::{desktop_site, site, spider};
use crate::services::Error;

fn put(settings: &SharedPreferences, key: &str, value: Value) {
    settings
        .change(|preferences| preferences.set(key.to_owned(), value))
        .unwrap();
}

struct Rig {
    _directory: tempfile::TempDir,
    settings: SharedPreferences,
    library: Arc<Library>,
}

fn rig() -> Rig {
    let directory = tempfile::tempdir().unwrap();
    let settings = SharedPreferences::deferred(directory.path().join("settings.preferences_pb"));
    std::fs::create_dir_all(directory.path().join("download")).unwrap();
    std::fs::write(directory.path().join("eh.db"), []).unwrap();
    let platform = Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    let library = Library::open(
        writer::open(&directory.path().join("eh.db"), Database::Eh, &platform).unwrap(),
        Arc::new(HostLocation::new(directory.path().join("download"))),
        settings.clone(),
        Arc::new(|| 1_700_000_000_000),
    )
    .unwrap();
    Rig {
        _directory: directory,
        settings,
        library,
    }
}

#[test]
fn the_spider_settings_are_the_stored_ones_at_each_read() {
    let rig = rig();
    let jar = Arc::new(MemoryJar::new());
    let source = spider(
        Arc::clone(&rig.library),
        Arc::new(Settings::new(rig.settings.clone())),
        Arc::clone(&jar) as Arc<dyn CookieJar>,
    )
    .unwrap();
    let first = source();
    assert_eq!(first.site, GallerySite::Public);
    assert_eq!(first.threads, 3);
    assert_eq!(first.delay, Duration::from_secs(1));
    assert_eq!(first.timeout_speed_level, 6);
    assert!(!first.download_original);
    assert!(!first.mpv_available);

    put(&rig.settings, "gallery_site_2", Value::Integer(1));
    put(&rig.settings, "download_thread_2", Value::Integer(5));
    put(&rig.settings, "download_delay_3", Value::Integer(250));
    put(&rig.settings, "timeout_speed_level", Value::Integer(8));
    put(&rig.settings, "download_origin_image", Value::Boolean(true));
    jar.store(
        &url::Url::parse("https://e-hentai.org").unwrap(),
        "hath_perks=m1.q-a5; Domain=e-hentai.org; Path=/",
    );
    let next = source();
    assert_eq!(next.site, GallerySite::ExHentai);
    assert_eq!(next.threads, 5);
    assert_eq!(next.delay, Duration::from_millis(250));
    assert_eq!(next.timeout_speed_level, 8);
    assert!(next.download_original);
    assert!(next.mpv_available);
}

#[test]
fn an_unusable_stored_value_keeps_the_last_spider_settings() {
    let rig = rig();
    let source = spider(
        Arc::clone(&rig.library),
        Arc::new(Settings::new(rig.settings.clone())),
        Arc::new(MemoryJar::new()),
    )
    .unwrap();
    put(&rig.settings, "download_thread_2", Value::Integer(4));
    assert_eq!(source().threads, 4);
    put(&rig.settings, "download_thread_2", Value::Boolean(true));
    assert_eq!(source().threads, 4);
}

#[test]
fn an_unusable_value_at_the_first_read_is_an_error() {
    let rig = rig();
    put(&rig.settings, "gallery_site_2", Value::Boolean(true));
    let settings = Arc::new(Settings::new(rig.settings.clone()));
    assert!(matches!(
        spider(
            Arc::clone(&rig.library),
            Arc::clone(&settings),
            Arc::new(MemoryJar::new())
        ),
        Err(Error::Data(_))
    ));
    assert!(matches!(site(settings), Err(Error::Data(_))));
}

#[test]
fn the_site_is_the_stored_one_at_each_read() {
    let rig = rig();
    let source = site(Arc::new(Settings::new(rig.settings.clone()))).unwrap();
    assert_eq!(source(), GallerySite::Public);
    put(&rig.settings, "gallery_site_2", Value::Integer(1));
    assert_eq!(source(), GallerySite::ExHentai);
    put(&rig.settings, "gallery_site_2", Value::Boolean(true));
    assert_eq!(source(), GallerySite::ExHentai);
}

#[test]
fn the_desktop_choice_is_the_stored_one_at_each_read() {
    let rig = rig();
    let source = desktop_site(rig.settings.clone());
    assert!(source());
    put(&rig.settings, "desktop_site", Value::Boolean(false));
    assert!(!source());
    put(&rig.settings, "desktop_site", Value::Integer(0));
    assert!(source());
}
