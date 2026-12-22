use std::fs::{self, File};
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::*;
use crate::testing::apk;

const PACKAGE: &str = "moe.example.app";

fn file(package: &str) -> (TempDir, PathBuf) {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("update.apk");
    fs::write(&path, apk(package)).unwrap();
    (directory, path)
}

fn check(path: &Path) -> Result<(), Error> {
    ensure_package(&mut File::open(path)?, PACKAGE)
}

#[test]
fn the_view_intent_is_the_installers_contract() {
    let file = Path::new("/cache/temp/update.apk");
    let view = View::of(PACKAGE, file);
    assert_eq!(view.authority, "moe.example.app.fileprovider");
    assert_eq!(view.file, file);
    assert_eq!(view.action(), "android.intent.action.VIEW");
    assert_eq!(view.mime_type(), "application/vnd.android.package-archive");
    assert_eq!(view.flags(), 0x1000_0001);
}

#[test]
fn the_settings_screen_is_the_applications() {
    let settings = UnknownSources::of(PACKAGE);
    assert_eq!(settings.data, "package:moe.example.app");
    assert_eq!(
        settings.action(),
        "android.settings.MANAGE_UNKNOWN_APP_SOURCES"
    );
}

#[test]
fn the_applications_apk_is_accepted() {
    let (_directory, path) = file(PACKAGE);
    assert!(check(&path).is_ok());
}

#[test]
fn another_applications_apk_is_refused() {
    let (_directory, path) = file("moe.other.app");
    assert!(matches!(check(&path), Err(Error::WrongPackage)));
}

#[test]
fn a_file_that_is_missing_or_not_an_apk_is_refused() {
    let directory = TempDir::new().unwrap();
    assert!(matches!(
        check(&directory.path().join("none.apk")),
        Err(Error::Io(_))
    ));
    let path = directory.path().join("text.apk");
    fs::write(&path, b"text").unwrap();
    assert!(matches!(check(&path), Err(Error::Package(_))));
}
