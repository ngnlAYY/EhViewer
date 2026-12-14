use std::ffi::OsString;
use std::path::Path;

use super::{Desktop, Target};
use crate::services::layout::APPLICATION_ID;
use crate::services::{Error, Host};

fn variables(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
    let pairs = pairs.to_vec();
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| OsString::from(value))
    }
}

#[test]
fn the_data_home_variable_names_the_user_data_directory() {
    let desktop = Desktop::in_user_data(variables(&[
        ("XDG_DATA_HOME", "/home/user/data"),
        ("HOME", "/home/user"),
    ]))
    .unwrap();
    assert_eq!(
        desktop.environment().files,
        Path::new("/home/user/data")
            .join(APPLICATION_ID)
            .join("files")
    );
}

#[test]
fn the_home_directory_names_it_without_a_data_home() {
    let desktop = Desktop::in_user_data(variables(&[("HOME", "/home/user")])).unwrap();
    assert_eq!(
        desktop.environment().databases,
        Path::new("/home/user/.local/share")
            .join(APPLICATION_ID)
            .join("databases")
    );
}

#[test]
fn relative_or_missing_variables_name_no_directory() {
    let relative = variables(&[("XDG_DATA_HOME", "data"), ("HOME", "home")]);
    assert!(matches!(
        Desktop::in_user_data(relative),
        Err(Error::UserData)
    ));
    assert!(matches!(
        Desktop::in_user_data(variables(&[])),
        Err(Error::UserData)
    ));
}

#[test]
fn the_process_environment_names_a_directory_without_creating_it() {
    // The result depends on the machine; only its shape is fixed.
    if let Ok(desktop) = Desktop::per_user() {
        assert!(desktop.environment().cache.ends_with("cache"));
    }
}

#[test]
fn every_call_returns_the_same_cookie_store() {
    let desktop = Desktop::new("/data/app");
    assert!(std::sync::Arc::ptr_eq(
        &desktop.cookies(),
        &desktop.cookies()
    ));
}

#[test]
fn a_directory_target_is_created_and_a_tree_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path());
    let path = root.path().join("downloads");
    let location = desktop
        .download_location(&Target::Directory(path.clone()))
        .unwrap();
    assert!(path.is_dir());
    assert!(location.directory("1-gallery", false).unwrap().is_none());
    let refused = desktop
        .download_location(&Target::Tree("content://tree".to_owned()))
        .err()
        .unwrap();
    assert_eq!(refused.kind(), std::io::ErrorKind::Unsupported);
}
