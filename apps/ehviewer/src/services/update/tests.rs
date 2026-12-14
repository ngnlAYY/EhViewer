use super::*;
use crate::services::{Desktop, Host};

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
    let installed = installed(desktop.environment());
    assert_eq!(installed.package, desktop.environment().package.name);
    assert_eq!(installed.version_name, env!("CARGO_PKG_VERSION"));
}
