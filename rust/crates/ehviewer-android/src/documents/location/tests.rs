use std::io::Write as _;
use std::sync::Arc;

use ehviewer_download::Location;

use super::DocumentLocation;
use crate::documents::DocumentStore;
use crate::documents::memory::{MemoryStore, ROOT};

fn location() -> (Arc<MemoryStore>, DocumentLocation<MemoryStore>) {
    let store = Arc::new(MemoryStore::default());
    (Arc::clone(&store), DocumentLocation::new(store, ROOT))
}

#[test]
fn a_missing_directory_is_none_unless_it_is_created() {
    let (_store, location) = location();
    assert!(location.directory("1-title", false).unwrap().is_none());
    let created = location.directory("1-title", true).unwrap().unwrap();
    created.write_file("001.jpg", b"page").unwrap();
    let again = location.directory("1-title", false).unwrap().unwrap();
    assert_eq!(again.read_file("001.jpg").unwrap(), b"page");
}

#[test]
fn a_file_of_the_same_name_is_not_a_directory() {
    let (store, location) = location();
    let id = store.create_file(ROOT, "1-title", "text/plain").unwrap();
    store.writer(&id).unwrap().write_all(b"x").unwrap();
    assert!(location.directory("1-title", false).unwrap().is_none());
}

#[test]
fn directories_lists_only_subdirectories() {
    let (store, location) = location();
    location.directory("b", true).unwrap();
    location.directory("a", true).unwrap();
    store.create_file(ROOT, "file", "text/plain").unwrap();
    assert_eq!(location.directories().unwrap(), ["a", "b"]);
    let missing = DocumentLocation::new(store, "missing");
    assert_eq!(missing.directories().unwrap(), [] as [String; 0]);
}

#[test]
fn a_directory_name_is_one_path_component() {
    let (_store, location) = location();
    assert!(location.directory("a/b", true).is_err());
    assert!(location.remove("..").is_err());
}

#[test]
fn removal_deletes_the_directory_and_ignores_a_missing_one() {
    let (store, location) = location();
    location.directory("1-title", true).unwrap();
    location.remove("1-title").unwrap();
    assert!(location.directory("1-title", false).unwrap().is_none());
    location.remove("1-title").unwrap();
    assert_eq!(store.children(ROOT).unwrap(), [] as [_; 0]);
}

#[test]
fn a_revoked_store_fails_the_calls() {
    let (store, location) = location();
    store
        .revoked
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(location.directories().is_err());
    assert!(location.directory("1-title", false).is_err());
    assert!(location.remove("1-title").is_err());
}

#[test]
fn the_root_directory_holds_files_beside_the_download_directories() {
    let (store, location) = location();
    let root = location.root().unwrap().unwrap();
    root.write_file(".nomedia", b"").unwrap();
    location.directory("1-title", true).unwrap();
    assert!(
        store
            .children(ROOT)
            .unwrap()
            .iter()
            .any(|entry| entry.name == ".nomedia")
    );
    assert!(root.exists(".nomedia").unwrap());
}

#[test]
fn a_root_that_is_not_a_directory_is_none() {
    let store = Arc::new(MemoryStore::default());
    assert!(
        DocumentLocation::new(store, "missing")
            .root()
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_directory_a_listing_saw_is_found_without_listing_again() {
    let (store, location) = location();
    location.directory("1-title", true).unwrap();
    location.directory("2-title", true).unwrap();
    assert_eq!(location.directories().unwrap(), ["1-title", "2-title"]);
    let listings = || store.listings.load(std::sync::atomic::Ordering::SeqCst);
    let listed = listings();
    assert!(location.directory("1-title", false).unwrap().is_some());
    assert!(location.directory("2-title", false).unwrap().is_some());
    assert_eq!(listings(), listed);
    assert!(location.directory("3-title", false).unwrap().is_none());
    assert_eq!(listings(), listed + 1);
}

#[test]
fn a_remembered_directory_that_has_gone_is_looked_up_again() {
    let (store, location) = location();
    let first = location.directory("1-title", true).unwrap().unwrap();
    first.write_file("a.jpg", b"page").unwrap();
    assert!(location.directory("1-title", false).unwrap().is_some());
    store.remove(&store.find(ROOT, "1-title").unwrap());
    assert!(location.directory("1-title", false).unwrap().is_none());
    let again = location.directory("1-title", true).unwrap().unwrap();
    again.write_file("b.jpg", b"page").unwrap();
    let found = location.directory("1-title", false).unwrap().unwrap();
    assert!(found.exists("b.jpg").unwrap());
    assert!(!found.exists("a.jpg").unwrap());
}
