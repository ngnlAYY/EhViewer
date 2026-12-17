use std::io::{Read, Write};

use super::FileStore;
use crate::documents::DocumentStore;
use crate::documents::{DocumentDirectory, Kind};
use ehviewer_spider::storage::Directory;
use std::sync::Arc;

#[test]
fn documents_are_created_listed_renamed_and_deleted() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_str().unwrap();
    let store = FileStore;
    assert!(store.is_directory(root));
    let sub = store.create_directory(root, "sub").unwrap();
    assert!(store.is_directory(&sub));
    let file = store.create_file(&sub, "a.txt", "text/plain").unwrap();
    assert!(!store.is_directory(&file));
    assert!(store.create_file(&sub, "a.txt", "text/plain").is_err());
    store.writer(&file).unwrap().write_all(b"hello").unwrap();
    let mut text = String::new();
    store
        .reader(&file)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "hello");
    let renamed = store.rename(&file, "b.txt").unwrap();
    let entries = store.children(&sub).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "b.txt");
    assert_eq!(entries[0].id, renamed);
    assert_eq!(entries[0].kind, Kind::File);
    let kinds: Vec<Kind> = store
        .children(root)
        .unwrap()
        .iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, [Kind::Directory]);
    store.delete(&renamed).unwrap();
    store.delete(&sub).unwrap();
    assert_eq!(store.children(root).unwrap(), [] as [_; 0]);
}

#[test]
fn names_with_separators_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_str().unwrap();
    let store = FileStore;
    assert!(store.create_file(root, "../a", "x").is_err());
    assert!(store.create_directory(root, "a/b").is_err());
    let file = store.create_file(root, "a", "x").unwrap();
    assert!(store.rename(&file, "b/c").is_err());
}

#[test]
fn a_directory_over_the_file_store_serves_the_spider() {
    let temp = tempfile::tempdir().unwrap();
    let directory = DocumentDirectory::new(Arc::new(FileStore), temp.path().to_str().unwrap());
    directory.write_file("a.tmp", b"data").unwrap();
    directory.rename("a.tmp", "a.jpg").unwrap();
    assert_eq!(directory.names().unwrap(), ["a.jpg"]);
    assert_eq!(std::fs::read(temp.path().join("a.jpg")).unwrap(), b"data");
}
