//! The settings screens' answers that reach the platform: documents, the
//! package install and the download location.

use std::fs;
use std::io::Read as _;
use std::path::PathBuf;

use ehviewer_effects::port::Error as EffectError;
use ehviewer_effects::request::{Request, Uri};
use ehviewer_screens::env::Offer;

use super::{Fixture, start};

const SQLITE_HEADER: &[u8] = b"SQLite format 3\0";

fn document(fixture: &Fixture, name: &str) -> PathBuf {
    let path = fixture.tree_root.join(name);
    fixture.recorder.set_document_file(Some(path.clone()));
    path
}

fn uri() -> Uri {
    Uri::new("content://document")
}

#[test]
fn the_log_dump_zips_the_reports_the_facts_and_the_device_log() {
    let fixture = start();
    let layout = &fixture.services.layout;
    let (parse_error, crash) = (
        layout.parse_error.clone().unwrap(),
        layout.crash.clone().unwrap(),
    );
    fs::create_dir_all(&parse_error).unwrap();
    fs::create_dir_all(&crash).unwrap();
    fs::write(parse_error.join("b-page.html"), "page").unwrap();
    fs::write(crash.join("crash-1.log"), "report").unwrap();
    fs::write(crash.join("a-crash.log"), "first").unwrap();
    fs::create_dir_all(crash.join("subdirectory")).unwrap();
    let target = document(&fixture, "log.zip");

    fixture
        .runtime
        .block_on(fixture.config().dump_log(uri()))
        .unwrap();

    let mut zip = zip::ZipArchive::new(fs::File::open(target).unwrap()).unwrap();
    let names: Vec<String> = zip.file_names().map(str::to_owned).collect();
    assert_eq!(names[..3], ["b-page.html", "a-crash.log", "crash-1.log"]);
    assert_eq!(names.len(), 4);
    assert!(names[3].starts_with("logcat-") && names[3].rsplit('.').next() == Some("txt"));
    let mut text = String::new();
    zip.by_index(3).unwrap().read_to_string(&mut text).unwrap();
    assert!(text.starts_with("======== PackageInfo ========\nPackageName="));
    assert!(text.ends_with("\n\nLOGLINE\n"));
    let mut report = String::new();
    zip.by_name("crash-1.log")
        .unwrap()
        .read_to_string(&mut report)
        .unwrap();
    assert_eq!(report, "report");
}

#[test]
fn a_report_directory_that_cannot_be_read_fails_the_dump() {
    let fixture = start();
    let crash = fixture.services.layout.crash.clone().unwrap();
    fs::remove_dir_all(&crash).unwrap();
    fs::write(&crash, "a file where the directory belongs").unwrap();
    document(&fixture, "log.zip");
    assert!(
        fixture
            .runtime
            .block_on(fixture.config().dump_log(uri()))
            .is_err()
    );
}

#[test]
fn a_log_dump_without_reports_holds_the_device_log_only() {
    let fixture = start();
    let target = document(&fixture, "log.zip");
    fixture
        .runtime
        .block_on(fixture.config().dump_log(uri()))
        .unwrap();
    let zip = zip::ZipArchive::new(fs::File::open(target).unwrap()).unwrap();
    assert_eq!(zip.len(), 1);
}

#[test]
fn a_document_that_cannot_be_opened_fails_each_step() {
    let fixture = start();
    let config = fixture.config();
    for work in [
        config.dump_log(uri()),
        config.export_database(uri()),
        config.import_database(uri()),
    ] {
        assert!(fixture.runtime.block_on(work).is_err());
    }
}

#[test]
fn a_document_its_provider_refuses_fails_the_step() {
    let fixture = start();
    let config = fixture.config();
    fixture.recorder.refuse_document_closes(true);
    document(&fixture, "log.zip");
    assert!(fixture.runtime.block_on(config.dump_log(uri())).is_err());
    let target = document(&fixture, "export.db");
    assert!(
        fixture
            .runtime
            .block_on(config.export_database(uri()))
            .is_err()
    );
    assert_eq!(fixture.recorder.removed_documents(), [uri()]);
    assert!(!target.exists());
}

/// Makes every export fail before it produces a byte: a directory stands
/// where the snapshot of the database belongs.
fn block_snapshot(fixture: &Fixture) {
    let mut path = fixture.services.layout.database.clone().into_os_string();
    path.push("-export");
    fs::create_dir(path).unwrap();
}

#[test]
fn a_database_that_cannot_be_copied_leaves_the_document_as_it_was() {
    let fixture = start();
    let target = document(&fixture, "export.db");
    fs::write(&target, "old").unwrap();
    block_snapshot(&fixture);
    let work = fixture.config().export_database(uri());
    assert!(fixture.runtime.block_on(work).is_err());
    assert_eq!(fs::read_to_string(&target).unwrap(), "old");
    assert_eq!(fixture.recorder.removed_documents(), [] as [_; 0]);
}

#[cfg(target_os = "linux")]
#[test]
fn a_document_that_cannot_be_written_is_removed() {
    let fixture = start();
    let target = fixture.tree_root.join("full.db");
    std::os::unix::fs::symlink("/dev/full", &target).unwrap();
    fixture.recorder.set_document_file(Some(target.clone()));
    let work = fixture.config().export_database(uri());
    assert!(fixture.runtime.block_on(work).is_err());
    assert_eq!(fixture.recorder.removed_documents(), [uri()]);
    assert!(!target.is_symlink());
}

#[test]
fn a_backup_that_cannot_be_copied_leaves_no_file() {
    let fixture = start();
    let default = fixture.services.default_downloads.clone();
    block_snapshot(&fixture);
    let work = fixture.config().backup_database();
    assert!(fixture.runtime.block_on(work).is_err());
    let left = fs::read_dir(&default)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "db"))
        .count();
    assert_eq!(left, 0);
}

#[test]
fn the_database_exports_to_a_document_and_imports_from_one() {
    let fixture = start();
    let config = fixture.config();
    let target = document(&fixture, "export.db");

    fixture
        .runtime
        .block_on(config.export_database(uri()))
        .unwrap();
    let exported = fs::read(&target).unwrap();
    assert!(exported.starts_with(SQLITE_HEADER));

    fixture
        .runtime
        .block_on(config.import_database(uri()))
        .unwrap();
    assert!(
        !fixture
            .services
            .layout
            .database
            .with_file_name("tmp.db")
            .exists()
    );

    fs::write(&target, "not a database").unwrap();
    assert!(
        fixture
            .runtime
            .block_on(config.import_database(uri()))
            .is_err()
    );
}

#[test]
fn the_backup_before_an_update_is_a_database_in_the_download_location() {
    let fixture = start();
    let config = fixture.config();
    let default = fixture.services.default_downloads.clone();

    fixture.runtime.block_on(config.backup_database()).unwrap();

    let backups: Vec<PathBuf> = fs::read_dir(&default)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "db"))
        .collect();
    assert_eq!(backups.len(), 1);
    assert!(fs::read(&backups[0]).unwrap().starts_with(SQLITE_HEADER));

    fs::remove_dir_all(&default).unwrap();
    assert!(fixture.runtime.block_on(config.backup_database()).is_err());
}

#[test]
fn a_downloaded_update_is_installed_through_the_platform() {
    let fixture = start();
    let config = fixture.config();
    let package = fixture.services.layout.update_package.clone();
    let offer = |path: &str| Offer {
        version: "99.0.0".to_owned(),
        changelog: String::new(),
        link: format!("{}{path}", fixture.server.origin()),
    };

    assert!(fixture.runtime.block_on(config.install_update()).is_err());
    assert_eq!(fixture.recorder.requests(), [] as [_; 0]);

    fixture
        .runtime
        .block_on(config.download_update(offer("/valid.apk")))
        .unwrap();
    fixture.runtime.block_on(config.install_update()).unwrap();
    assert_eq!(
        fixture.recorder.requests(),
        [Request::InstallPackage(package)]
    );

    fixture.recorder.fail_with(Some(EffectError::Denied));
    let denied = fixture.runtime.block_on(async {
        let work = config.install_update();
        config.resumed();
        work.await
    });
    assert_eq!(
        denied.unwrap_err().key(),
        Some(ehviewer_i18n::Str::PermissionDenied)
    );
    fixture.recorder.fail_with(Some(EffectError::Unsupported));
    assert!(fixture.runtime.block_on(config.install_update()).is_err());
}

#[test]
fn a_changed_location_reaches_the_running_download_manager() {
    let fixture = start();
    let config = fixture.config();
    let location = fixture.services.downloads.library().location().clone();
    let default = fixture.services.default_downloads.clone();

    location.directory("before", true).unwrap();
    assert!(default.join("before").is_dir());

    fixture
        .runtime
        .block_on(config.use_tree(Uri::new("content://tree/1")))
        .unwrap();
    location.directory("granted", true).unwrap();
    assert!(fixture.tree_root.join("granted").is_dir());

    let unreachable = fixture
        .runtime
        .block_on(config.use_tree(Uri::new("content://tree/unreachable")));
    assert!(unreachable.is_err());
    assert_eq!(config.shown_location(), "tree content://tree/1");
    location.directory("kept", true).unwrap();
    assert!(fixture.tree_root.join("kept").is_dir());

    fixture.runtime.block_on(config.use_default_directory());
    location.directory("after", true).unwrap();
    assert!(default.join("after").is_dir());

    fixture
        .runtime
        .block_on(config.use_tree(Uri::new("content://tree/1")))
        .unwrap();
    fixture
        .runtime
        .block_on(config.use_app_directory())
        .unwrap();
    location.directory("again", true).unwrap();
    assert!(default.join("again").is_dir());
}
