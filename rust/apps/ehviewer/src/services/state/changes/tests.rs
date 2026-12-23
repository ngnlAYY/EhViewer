use std::fs;
use std::path::Path;

use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::store::PreferencesFile;

use crate::services::testing::{Reply, Server, start, start_at};
use crate::services::{Error, Services, Startup};

#[test]
fn the_crash_log_setting_is_stored_and_applied() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    assert!(
        services
            .settings
            .with(Startup::from_preferences)
            .unwrap()
            .unwrap()
            .save_crash_log
    );
    services.changes().set_save_crash_log(false).unwrap();
    assert_eq!(
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("save_crash_log"),
        Some(&Value::Boolean(false))
    );
    services.changes().set_save_crash_log(true).unwrap();
}

const USER_CONFIG: &str =
    include_str!("../../../../../../crates/ehviewer-net/test_data/user_config.html");

/// Services signed in over a server that serves the settings page.
fn signed_in(origin: &str, root: &Path) -> Services {
    let services = start_at(root, origin).unwrap();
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
    runtime.block_on(Server::start(move |request| {
        let target = request.target.as_str();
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
        .block_on(services.changes().set_gallery_site(GallerySite::ExHentai));

    assert!(changed.is_ok());
    assert_eq!(settings_requests(&server), 1);
    assert_eq!(
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("gallery_site_2"),
        Some(&Value::Integer(1))
    );
}

#[test]
fn a_site_change_without_an_account_or_without_a_change_makes_no_request() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = settings_server(&runtime, USER_CONFIG);
    let root = tempfile::tempdir().unwrap();
    let services = start_at(root.path(), &server.origin()).unwrap();
    let handle = services.handle();

    handle
        .block_on(services.changes().set_gallery_site(GallerySite::ExHentai))
        .unwrap();
    services
        .settings
        .change(|preferences| preferences.set("has_signed_in".to_owned(), Value::Boolean(true)))
        .unwrap();
    handle
        .block_on(services.changes().set_gallery_site(GallerySite::ExHentai))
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
        .block_on(services.changes().set_gallery_site(GallerySite::ExHentai));

    assert!(changed.is_ok());
    assert_eq!(
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("gallery_site_2"),
        Some(&Value::Integer(1))
    );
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
        .block_on(services.changes().set_gallery_site(GallerySite::ExHentai));

    assert!(matches!(changed, Err(Error::Data(_))));
    assert_eq!(
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("gallery_site_2"),
        Some(&Value::Integer(1))
    );
}

#[test]
fn the_settings_file_is_read_once_and_later_changes_replace_it() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    services.flush();
    fs::write(&services.layout.settings, [0xff_u8; 8]).unwrap();

    services
        .handle()
        .block_on(services.changes().set_gallery_site(GallerySite::ExHentai))
        .unwrap();
    services.flush();

    let stored = PreferencesFile::new(&services.layout.settings)
        .read()
        .unwrap();
    assert_eq!(stored.get("gallery_site_2"), Some(&Value::Integer(1)));
}
