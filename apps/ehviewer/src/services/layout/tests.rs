use std::fs;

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
    assert_eq!(layout.image_cache, root.join("cache/image_cache"));
    assert_eq!(layout.info_cache, root.join("cache/spider_info_v2_1"));
    assert_eq!(layout.temp, root.join("cache/temp"));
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
fn clear_temp_empties_or_creates_the_scratch_directory() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    layout.clear_temp().unwrap();
    fs::write(layout.temp.join("page"), b"x").unwrap();
    layout.clear_temp().unwrap();
    assert_eq!(fs::read_dir(&layout.temp).unwrap().count(), 0);
}
