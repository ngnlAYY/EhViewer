use std::fs;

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

fn view(path: &Path) -> View {
    View {
        authority: format!("{PACKAGE}.fileprovider"),
        file: path.to_owned(),
    }
}

#[test]
fn the_view_intent_is_the_installers_contract() {
    let view = view(Path::new("/cache/temp/update.apk"));
    assert_eq!(view.action(), "android.intent.action.VIEW");
    assert_eq!(view.mime_type(), "application/vnd.android.package-archive");
    assert_eq!(view.flags(), 0x1000_0001);
    let settings = UnknownSources {
        data: "package:x".into(),
    };
    assert_eq!(
        settings.action(),
        "android.settings.MANAGE_UNKNOWN_APP_SOURCES"
    );
    assert_eq!(
        INSTALL_PERMISSION,
        "android.permission.REQUEST_INSTALL_PACKAGES"
    );
}

#[test]
fn before_api_26_the_installer_starts_at_once() {
    let (_directory, path) = file(PACKAGE);
    let (_, step) = Flow::start(PACKAGE, &path, 25).unwrap();
    assert_eq!(step, Step::Install(view(&path)));
}

#[test]
fn an_allowed_application_installs_after_one_question() {
    let (_directory, path) = file(PACKAGE);
    let (mut flow, step) = Flow::start(PACKAGE, &path, 26).unwrap();
    assert_eq!(step, Step::CanInstall);
    assert_eq!(
        flow.answer(Answer::CanInstall(true)),
        Step::Install(view(&path))
    );
}

#[test]
fn a_granted_permission_is_checked_once_more() {
    let (_directory, path) = file(PACKAGE);
    let (mut flow, _) = Flow::start(PACKAGE, &path, 34).unwrap();
    assert_eq!(
        flow.answer(Answer::CanInstall(false)),
        Step::RequestPermission
    );
    assert_eq!(flow.answer(Answer::Permission(true)), Step::CanInstall);
    assert_eq!(
        flow.answer(Answer::CanInstall(true)),
        Step::Install(view(&path))
    );
}

#[test]
fn a_refused_permission_opens_the_settings_and_asks_again() {
    let (_directory, path) = file(PACKAGE);
    let (mut flow, _) = Flow::start(PACKAGE, &path, 34).unwrap();
    flow.answer(Answer::CanInstall(false));
    let step = flow.answer(Answer::Permission(false));
    assert_eq!(
        step,
        Step::OpenSettings(UnknownSources {
            data: format!("package:{PACKAGE}")
        })
    );
    assert_eq!(flow.answer(Answer::SettingsClosed), Step::RequestPermission);
    assert_eq!(flow.answer(Answer::Permission(false)), Step::CanInstall);
    assert_eq!(flow.answer(Answer::CanInstall(false)), Step::Denied);
}

#[test]
fn settings_that_allow_installing_end_in_the_installer() {
    let (_directory, path) = file(PACKAGE);
    let (mut flow, _) = Flow::start(PACKAGE, &path, 34).unwrap();
    flow.answer(Answer::CanInstall(false));
    flow.answer(Answer::Permission(false));
    flow.answer(Answer::SettingsClosed);
    assert_eq!(flow.answer(Answer::Permission(true)), Step::CanInstall);
    assert_eq!(
        flow.answer(Answer::CanInstall(true)),
        Step::Install(view(&path))
    );
}

#[test]
fn an_answer_out_of_turn_denies_and_ends_the_flow() {
    let (_directory, path) = file(PACKAGE);
    let (mut flow, _) = Flow::start(PACKAGE, &path, 34).unwrap();
    assert_eq!(flow.answer(Answer::SettingsClosed), Step::Denied);
    assert_eq!(flow.answer(Answer::CanInstall(true)), Step::Denied);
}

#[test]
fn another_applications_apk_is_refused() {
    let (_directory, path) = file("moe.other.app");
    assert!(matches!(
        Flow::start(PACKAGE, &path, 34),
        Err(Error::WrongPackage)
    ));
}

#[test]
fn a_file_that_is_missing_or_not_an_apk_is_refused() {
    let directory = TempDir::new().unwrap();
    assert!(matches!(
        Flow::start(PACKAGE, &directory.path().join("none.apk"), 34),
        Err(Error::Io(_))
    ));
    let path = directory.path().join("text.apk");
    fs::write(&path, b"text").unwrap();
    assert!(matches!(
        Flow::start(PACKAGE, &path, 34),
        Err(Error::Package(_))
    ));
}
