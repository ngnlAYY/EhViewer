use std::fs;

use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_testing::{Reply, Server};
use tempfile::TempDir;

use super::*;
use crate::install::{Answer, Step};
use crate::testing::{apk, engine};

const PACKAGE: &str = "moe.example.app";

fn updater(server: &Server, directory: &TempDir) -> Updater {
    let mut installed = Installed::new(PACKAGE, "1.0.0");
    installed.abis = vec!["arm64-v8a".into()];
    Updater::new(
        engine(),
        Endpoint::at(server.url("/repos/owner/name")),
        installed,
        SharedPreferences::new(directory.path().join("preferences.pb")),
    )
}

fn release(server: &Server) -> String {
    format!(
        r#"{{"tag_name":"2.0.0","body":"Fixes","html_url":"page","assets":[
            {{"name":"app-universal.apk","url":"{}"}},
            {{"name":"app-arm64-v8a.apk","url":"{}"}}]}}"#,
        server.url("/asset/universal"),
        server.url("/asset/arm64"),
    )
}

#[tokio::test]
async fn a_release_is_checked_downloaded_and_prepared_for_install() {
    let package = apk(PACKAGE);
    let bytes = package.clone();
    let announced = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let body = std::sync::Arc::clone(&announced);
    let server = Server::start(move |request| {
        if request.target.ends_with("latest") {
            Reply::ok(body.lock().unwrap().as_bytes())
        } else {
            Reply::ok(&bytes)
        }
    })
    .await;
    *announced.lock().unwrap() = release(&server);
    let directory = TempDir::new().unwrap();
    let updater = updater(&server, &directory).with_timing(Timing::default());
    assert_eq!(updater.installed().package, PACKAGE);

    let found = updater.check(true).await.unwrap().unwrap();
    assert_eq!(found.version, "2.0.0");
    assert_eq!(found.changelog, "Fixes");
    assert_eq!(found.download_link, server.url("/asset/arm64"));
    assert!(updater.settings().last_update_time().unwrap() > 1_000_000_000);
    assert!(updater.check(false).await.unwrap().is_none());

    let target = directory.path().join("update.apk");
    let mut received = 0;
    updater
        .download(&found, &target, |progress| received = progress.received)
        .await
        .unwrap();
    assert_eq!(fs::read(&target).unwrap(), package);
    assert_eq!(received, u64::try_from(package.len()).unwrap());

    let (mut flow, step) = updater.install(&target, 34).unwrap();
    assert_eq!(step, Step::CanInstall);
    let Step::Install(view) = flow.answer(Answer::CanInstall(true)) else {
        panic!("the installer starts");
    };
    assert_eq!(view.authority, "moe.example.app.fileprovider");
    assert_eq!(view.file, target);
}

#[tokio::test]
async fn the_installed_release_is_not_offered_again() {
    let server = Server::start(|_| {
        Reply::ok(
            r#"{"tag_name":"1.0.0","body":"","html_url":"","assets":[{"name":"a.apk","url":"u"}]}"#,
        )
    })
    .await;
    let directory = TempDir::new().unwrap();
    let updater = updater(&server, &directory);
    assert!(
        updater
            .check_at(
                Instant {
                    seconds: 5_000_000_000,
                    nanos: 0
                },
                false
            )
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(server.paths(), ["/repos/owner/name/releases/latest"]);
}

#[tokio::test]
async fn a_clock_outside_the_supported_range_is_an_error() {
    let server = Server::start(|_| Reply::ok("")).await;
    let directory = TempDir::new().unwrap();
    let updater = updater(&server, &directory);
    let now = Instant {
        seconds: i64::MAX,
        nanos: 0,
    };
    assert!(matches!(
        updater.check_at(now, false).await,
        Err(Error::Policy(_))
    ));
    assert_eq!(server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn a_stored_speed_of_another_type_stops_the_download() {
    let server = Server::start(|_| Reply::ok("")).await;
    let directory = TempDir::new().unwrap();
    let preferences = SharedPreferences::new(directory.path().join("preferences.pb"));
    preferences
        .change(|values| {
            values.set(
                "timeout_speed_level".into(),
                ehviewer_preferences::preferences::Value::Boolean(true),
            );
        })
        .unwrap();
    let updater = Updater::new(
        engine(),
        Endpoint::at(server.url("/")),
        Installed::new(PACKAGE, "1.0.0"),
        preferences,
    );
    let release = Release {
        version: String::new(),
        changelog: String::new(),
        download_link: server.url("/"),
    };
    let result = updater
        .download(&release, &directory.path().join("update.apk"), |_| {})
        .await;
    assert!(matches!(result, Err(Error::SettingType(_))));
    assert_eq!(server.requests(), [] as [_; 0]);
}

#[test]
fn the_clock_reads_the_present() {
    assert!(now().seconds > 1_700_000_000);
}
