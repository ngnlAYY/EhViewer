use super::*;
use crate::services::testing::{Reply, Server, layout};
use crate::services::{Desktop, Host, Services};
use ehviewer_preferences::preferences::Value;

#[test]
fn the_endpoint_is_the_repository_of_the_package() {
    assert_eq!(
        format!("{:?}", endpoint()),
        "Endpoint { api: \"https://api.github.com/repos/ngnlAYY/EhViewer\", token: None }"
    );
}

#[test]
fn the_installed_build_is_the_package_of_the_environment() {
    let desktop = Desktop::new("/data/app");
    let installed = installed(
        desktop.environment(),
        Build::parse("abc1234", "1700000000", false),
    );
    assert_eq!(installed.package, desktop.environment().package.name);
    assert_eq!(installed.version_name, env!("CARGO_PKG_VERSION"));
    assert_eq!(installed.commit_sha, "abc1234");
    assert_eq!(installed.commit_time, 1_700_000_000);
    assert!(installed.snapshot);
}

#[test]
fn a_release_build_is_not_a_snapshot() {
    let desktop = Desktop::new("/data/app");
    let installed = installed(desktop.environment(), Build::parse("abc1234", "1", true));
    assert!(!installed.snapshot);
}

/// A desktop platform whose releases are served from `api`.
struct Releases {
    desktop: Desktop,
    api: String,
}

impl Host for Releases {
    fn environment(&self) -> &crate::services::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> std::sync::Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> std::sync::Arc<dyn crate::services::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> std::sync::Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &crate::services::Target,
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
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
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
    let stored = services.settings.with(Clone::clone).unwrap();
    assert!(matches!(
        stored.get("last_update_time"),
        Some(Value::Long(seconds)) if *seconds > 1_700_000_000
    ));
    assert_eq!(
        services.layout.update_package,
        layout(root.path()).temp.join("update.apk")
    );
}
