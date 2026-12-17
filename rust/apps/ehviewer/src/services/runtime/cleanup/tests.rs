use std::fs::{self, File, FileTimes};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use ehviewer_download::HostLocation;

use super::{delete_content, keep_no_media, trim_directory};

fn file_modified(path: &Path, seconds: u64) {
    let file = File::create(path).unwrap();
    file.set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
        .unwrap();
}

fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn deleting_content_keeps_the_directory_and_removes_nested_entries() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("temp");
    fs::create_dir_all(directory.join("nested/deeper")).unwrap();
    fs::write(directory.join("nested/deeper/page"), b"x").unwrap();
    fs::write(directory.join("file"), b"x").unwrap();

    delete_content(&directory).unwrap();

    assert!(directory.is_dir());
    assert_eq!(names(&directory), Vec::<String>::new());
}

#[test]
fn deleting_the_content_of_a_missing_directory_creates_it() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("a/b");
    delete_content(&directory).unwrap();
    assert!(directory.is_dir());
}

#[test]
fn a_file_where_the_directory_belongs_is_an_error() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("temp");
    fs::write(&path, b"x").unwrap();
    assert!(delete_content(&path).is_err());
    assert!(trim_directory(&path, 10).is_err());
}

#[test]
fn trimming_keeps_the_newest_entries() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crash");
    fs::create_dir(&directory).unwrap();
    for (name, seconds) in [("old", 10), ("newest", 50), ("middle", 30), ("older", 20)] {
        file_modified(&directory.join(name), seconds);
    }

    trim_directory(&directory, 2).unwrap();

    assert_eq!(names(&directory), ["middle", "newest"]);
}

#[test]
fn trimming_keeps_everything_up_to_the_limit_and_creates_a_missing_directory() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("parse_error");
    trim_directory(&directory, 10).unwrap();
    assert!(directory.is_dir());
    file_modified(&directory.join("one"), 1);
    trim_directory(&directory, 10).unwrap();
    assert_eq!(names(&directory), ["one"]);
    trim_directory(&directory, 0).unwrap();
    assert_eq!(names(&directory), Vec::<String>::new());
}

#[test]
fn trimming_deletes_an_empty_directory_but_not_one_with_files() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crash");
    fs::create_dir_all(directory.join("empty")).unwrap();
    fs::create_dir_all(directory.join("full")).unwrap();
    fs::write(directory.join("full/page"), b"x").unwrap();

    trim_directory(&directory, 0).unwrap();

    assert_eq!(names(&directory), ["full"]);
    assert!(directory.join("full/page").is_file());
}

#[test]
fn the_marker_follows_the_media_scan_setting() {
    let root = tempfile::tempdir().unwrap();
    let location = HostLocation::new(root.path());
    let marker = root.path().join(".nomedia");

    keep_no_media(&location, false).unwrap();
    assert!(marker.is_file());
    fs::write(&marker, b"kept").unwrap();
    keep_no_media(&location, false).unwrap();
    assert_eq!(fs::read(&marker).unwrap(), b"kept");

    keep_no_media(&location, true).unwrap();
    assert!(!marker.exists());
    keep_no_media(&location, true).unwrap();
}

#[test]
fn a_location_without_a_root_directory_is_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let location = HostLocation::new(root.path().join("missing"));
    keep_no_media(&location, false).unwrap();
    keep_no_media(&location, true).unwrap();
    assert!(!root.path().join("missing").exists());
}
