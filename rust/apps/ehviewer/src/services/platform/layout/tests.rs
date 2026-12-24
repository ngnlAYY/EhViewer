use std::fs;
use std::path::PathBuf;

use super::{APPLICATION_ID, Layout};
use crate::services::{Desktop, Host};

fn layout(root: &std::path::Path) -> Layout {
    Layout::of(Desktop::new(root).environment())
}

#[test]
fn paths_follow_the_application_directories() {
    let root = std::path::Path::new("/data/app");
    let layout = layout(root);
    assert_eq!(layout.database, root.join("databases/eh.db"));
    assert_eq!(
        layout.settings,
        root.join(format!(
            "files/datastore/{APPLICATION_ID}_preferences.preferences_pb"
        ))
    );
    assert_eq!(
        layout.search_database,
        root.join("databases/search_database.db")
    );
    assert_eq!(
        layout.remembered,
        root.join("files/datastore/Remembered.preferences_pb")
    );
    assert_eq!(layout.versions, root.join("files/versions.preferences_pb"));
    assert_eq!(layout.image_cache, root.join("cache/image_cache"));
    assert_eq!(layout.info_cache, root.join("cache/spider_info_v2_1"));
    assert_eq!(layout.thumb_cache, root.join("cache/thumb"));
    assert_eq!(layout.tag_translations, root.join("files/tag-translations"));
    assert_eq!(layout.temp, root.join("cache/temp"));
    assert_eq!(layout.update_package, root.join("cache/temp/update.apk"));
    assert_eq!(layout.external_temp, Some(root.join("shared/cache/temp")));
    assert_eq!(layout.crash, Some(root.join("shared/files/crash")));
    assert_eq!(
        layout.parse_error,
        Some(root.join("shared/files/parse_error"))
    );
}

#[test]
fn without_shared_storage_there_are_no_reports_and_one_scratch_directory() {
    let mut environment = Desktop::new("/data/app").environment().clone();
    environment.external_files = None;
    environment.external_cache = None;
    let layout = Layout::of(&environment);
    assert_eq!(layout.external_temp, None);
    assert_eq!(layout.crash, None);
    assert_eq!(layout.parse_error, None);
}

#[test]
fn shared_storage_holds_the_reports_and_a_second_scratch_directory() {
    let mut environment = Desktop::new("/data/app").environment().clone();
    environment.external_files = Some(PathBuf::from("/sdcard/files"));
    environment.external_cache = Some(PathBuf::from("/sdcard/cache"));
    let layout = Layout::of(&environment);
    assert_eq!(layout.crash, Some(PathBuf::from("/sdcard/files/crash")));
    assert_eq!(
        layout.parse_error,
        Some(PathBuf::from("/sdcard/files/parse_error"))
    );
    assert_eq!(
        layout.external_temp,
        Some(PathBuf::from("/sdcard/cache/temp"))
    );
}

#[test]
fn create_makes_the_directories_and_an_empty_database_file_once() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    layout.create().unwrap();
    assert_eq!(fs::metadata(&layout.database).unwrap().len(), 0);
    assert!(layout.settings.parent().unwrap().is_dir());
    fs::write(&layout.database, b"kept").unwrap();
    layout.create().unwrap();
    assert_eq!(fs::read(&layout.database).unwrap(), b"kept");
}

#[test]
fn a_file_where_a_directory_belongs_fails_create() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::write(root.path().join("databases"), b"file").unwrap();
    assert!(matches!(
        layout.create(),
        Err(crate::services::Error::Directory(_))
    ));
    fs::remove_file(root.path().join("databases")).unwrap();
    fs::write(root.path().join("files"), b"file").unwrap();
    assert!(matches!(
        layout.create(),
        Err(crate::services::Error::Directory(_))
    ));
}

#[test]
fn clear_temp_empties_or_creates_the_scratch_directories() {
    let root = tempfile::tempdir().unwrap();
    let mut layout = layout(root.path());
    layout.external_temp = Some(root.path().join("external/temp"));
    layout.clear_temp().unwrap();
    for directory in [&layout.temp, layout.external_temp.as_ref().unwrap()] {
        fs::create_dir_all(directory.join("nested")).unwrap();
        fs::write(directory.join("nested/page"), b"x").unwrap();
        fs::write(directory.join("page"), b"x").unwrap();
    }
    layout.clear_temp().unwrap();
    for directory in [&layout.temp, layout.external_temp.as_ref().unwrap()] {
        assert!(directory.is_dir());
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }
}

#[test]
fn a_scratch_path_that_is_a_file_fails_but_the_other_directory_is_emptied() {
    let root = tempfile::tempdir().unwrap();
    let mut layout = layout(root.path());
    layout.external_temp = Some(root.path().join("external/temp"));
    fs::create_dir_all(layout.temp.parent().unwrap()).unwrap();
    fs::write(&layout.temp, b"file").unwrap();
    fs::create_dir_all(layout.external_temp.as_ref().unwrap()).unwrap();
    fs::write(layout.external_temp.as_ref().unwrap().join("page"), b"x").unwrap();

    assert!(matches!(
        layout.clear_temp(),
        Err(crate::services::Error::Directory(_))
    ));
    assert_eq!(
        fs::read_dir(layout.external_temp.as_ref().unwrap())
            .unwrap()
            .count(),
        0
    );
}
