use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ehviewer_spider::storage::Directory;

use super::DocumentDirectory;
use crate::documents::DocumentStore;
use crate::documents::memory::{MemoryStore, ROOT};

fn rig() -> (Arc<MemoryStore>, DocumentDirectory<MemoryStore>) {
    let store = Arc::new(MemoryStore::default());
    let directory = DocumentDirectory::new(Arc::clone(&store), ROOT);
    (store, directory)
}

fn text(directory: &DocumentDirectory<MemoryStore>, name: &str) -> String {
    let mut text = String::new();
    directory
        .open(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

#[test]
fn files_are_created_listed_read_renamed_and_deleted() {
    let (store, directory) = rig();
    assert!(!directory.exists("a.jpg").unwrap());
    directory.write_file("a.jpg", b"one").unwrap();
    assert!(directory.exists("a.jpg").unwrap());
    assert_eq!(
        store.mime(&store.find(ROOT, "a.jpg").unwrap()),
        "image/jpeg"
    );
    assert_eq!(text(&directory, "a.jpg"), "one");
    assert_eq!(directory.read_file("a.jpg").unwrap(), b"one");
    directory.rename("a.jpg", "b.jpg").unwrap();
    assert_eq!(directory.names().unwrap(), ["b.jpg"]);
    directory.delete("b.jpg").unwrap();
    directory.delete("b.jpg").unwrap();
    assert_eq!(directory.names().unwrap(), Vec::<String>::new());
}

#[test]
fn creating_an_existing_name_replaces_the_content_in_place() {
    let (store, directory) = rig();
    directory.write_file("a.xml", b"long content").unwrap();
    directory.write_file("a.xml", b"new").unwrap();
    assert_eq!(directory.read_file("a.xml").unwrap(), b"new");
    assert_eq!(directory.names().unwrap(), ["a.xml"]);
    assert_eq!(store.mime(&store.find(ROOT, "a.xml").unwrap()), "text/xml");
}

#[test]
fn a_taken_name_without_an_extension_is_numbered_without_a_dot() {
    let (store, _) = rig();
    store.create_directory(ROOT, "sub").unwrap();
    store.create_directory(ROOT, "sub").unwrap();
    assert!(store.find(ROOT, "sub (1)").is_some());
}

#[test]
fn a_rename_replaces_the_target() {
    let (_, directory) = rig();
    directory.write_file("a.jpg.tmp", b"new").unwrap();
    directory.write_file("a.jpg", b"old").unwrap();
    directory.rename("a.jpg.tmp", "a.jpg").unwrap();
    assert_eq!(directory.names().unwrap(), ["a.jpg"]);
    assert_eq!(text(&directory, "a.jpg"), "new");
    directory.rename("a.jpg", "a.jpg").unwrap();
    assert!(directory.exists("a.jpg").unwrap());
}

#[test]
fn renaming_a_missing_file_is_not_found() {
    let (_, directory) = rig();
    let error = directory.rename("a", "b").unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(
        directory.open("a").err().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn a_rename_the_provider_reports_as_failed_but_did_is_done() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.rename_fails_after.store(true, Ordering::SeqCst);
    directory.rename("a", "b").unwrap();
    assert_eq!(directory.names().unwrap(), ["b"]);
}

#[test]
fn a_failed_rename_is_an_error() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.rename_fails.store(true, Ordering::SeqCst);
    assert!(directory.rename("a", "b").is_err());
    assert_eq!(directory.names().unwrap(), ["a"]);
}

#[test]
fn a_delete_the_provider_reports_as_failed_but_did_is_done() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.delete_fails_after.store(true, Ordering::SeqCst);
    directory.delete("a").unwrap();
    assert_eq!(directory.names().unwrap(), Vec::<String>::new());
}

#[test]
fn a_failed_delete_is_an_error() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.delete_fails.store(true, Ordering::SeqCst);
    assert!(directory.delete("a").is_err());
    assert!(directory.exists("a").unwrap());
}

#[test]
fn a_directory_is_not_a_file() {
    let (store, directory) = rig();
    store.create_directory(ROOT, "sub").unwrap();
    directory.write_file("a", b"x").unwrap();
    assert_eq!(directory.names().unwrap(), ["a"]);
    assert!(!directory.exists("sub").unwrap());
    directory.delete("sub").unwrap();
    assert!(store.find(ROOT, "sub").is_some());
}

#[test]
fn names_are_one_path_component() {
    let (_, directory) = rig();
    for name in ["", ".", "..", "a/b", "a\0b"] {
        assert_eq!(
            directory.exists(name).unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput
        );
    }
    assert!(directory.rename("a", "b/c").is_err());
}

#[test]
fn writing_pages_lists_the_folder_once() {
    let (store, directory) = rig();
    assert_eq!(directory.names().unwrap(), Vec::<String>::new());
    for page in 0..64 {
        let temp = format!("{page}.jpg.tmp");
        directory.write_file(&temp, b"page").unwrap();
        directory.rename(&temp, &format!("{page}.jpg")).unwrap();
    }
    assert_eq!(store.listings.load(Ordering::SeqCst), 1);
    assert_eq!(directory.names().unwrap().len(), 64);
}

#[test]
fn a_target_another_program_added_is_still_replaced() {
    for refuses in [false, true] {
        let (store, directory) = rig();
        store.rename_refuses_taken.store(refuses, Ordering::SeqCst);
        directory.write_file("a.jpg.tmp", b"new").unwrap();
        let other = store.create_file(ROOT, "a.jpg", "image/jpeg").unwrap();
        directory.rename("a.jpg.tmp", "a.jpg").unwrap();
        assert_eq!(directory.names().unwrap(), ["a.jpg"]);
        assert_ne!(store.find(ROOT, "a.jpg").unwrap(), other);
        assert_eq!(text(&directory, "a.jpg"), "new");
    }
}

#[test]
fn a_target_another_program_deleted_does_not_stop_a_rename() {
    let (store, directory) = rig();
    directory.write_file("a.jpg", b"old").unwrap();
    directory.write_file("a.jpg.tmp", b"new").unwrap();
    store.remove(&store.find(ROOT, "a.jpg").unwrap());
    directory.rename("a.jpg.tmp", "a.jpg").unwrap();
    assert_eq!(directory.names().unwrap(), ["a.jpg"]);
    assert_eq!(text(&directory, "a.jpg"), "new");
}

#[test]
fn a_file_another_program_added_is_found_when_read() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.create_file(ROOT, "b", "text/plain").unwrap();
    assert!(directory.exists("b").unwrap());
}

#[test]
fn a_known_name_is_found_without_listing_again() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    let before = store.listings.load(Ordering::SeqCst);
    assert!(directory.exists("a").unwrap());
    assert_eq!(directory.read_file("a").unwrap(), b"x");
    assert_eq!(store.listings.load(Ordering::SeqCst), before);
    assert!(!directory.exists("b").unwrap());
    assert_eq!(store.listings.load(Ordering::SeqCst), before + 1);
}

#[test]
fn a_file_removed_elsewhere_fails_once_then_is_gone() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.remove(&store.find(ROOT, "a").unwrap());
    assert_eq!(
        directory.open("a").err().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    assert!(!directory.exists("a").unwrap());
    directory.write_file("b", b"x").unwrap();
    store.remove(&store.find(ROOT, "b").unwrap());
    assert_eq!(
        directory.create("b").err().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn a_revoked_permission_fails_every_call() {
    let (store, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    store.revoked.store(true, Ordering::SeqCst);
    for error in [
        directory.names().err().unwrap(),
        directory.create("b").err().unwrap(),
        directory.open("a").err().unwrap(),
        directory.delete("a").unwrap_err(),
    ] {
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }
}

#[test]
fn a_large_file_is_written_in_chunks() {
    let (store, directory) = rig();
    let chunk = vec![7_u8; 1 << 20];
    let mut writer = directory.create("big").unwrap();
    for _ in 0..8 {
        writer.write_all(&chunk).unwrap();
    }
    writer.flush().unwrap();
    drop(writer);
    assert_eq!(
        store.content(&store.find(ROOT, "big").unwrap()).len(),
        8 << 20
    );
    let mut length = 0;
    let mut reader = directory.open("big").unwrap();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = reader.read(&mut buffer).unwrap();
        if read == 0 {
            break;
        }
        length += read;
    }
    assert_eq!(length, 8 << 20);
}

#[test]
fn a_store_without_files_offers_none_and_a_missing_name_is_not_found() {
    let (_, directory) = rig();
    directory.write_file("a", b"x").unwrap();
    assert!(directory.open_file("a").unwrap().is_none());
    assert_eq!(
        directory.open_file("missing").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn a_file_opens_for_random_access() {
    let (_, directory) = rig();
    directory
        .create("a")
        .unwrap()
        .write_all(b"0123456789")
        .unwrap();
    let mut reader = directory.open_seekable("a").unwrap();
    reader.seek(SeekFrom::Start(6)).unwrap();
    let mut tail = String::new();
    reader.read_to_string(&mut tail).unwrap();
    assert_eq!(tail, "6789");
    assert_eq!(
        directory.open_seekable("missing").err().unwrap().kind(),
        io::ErrorKind::NotFound
    );
}
