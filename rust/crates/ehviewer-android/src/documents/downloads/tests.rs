use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_spider::storage::Downloads;

use super::{DocumentDownloads, DownloadRecords};
use crate::documents::memory::{MemoryStore, ROOT};
use crate::documents::{DocumentStore, Kind, locked};

#[derive(Default)]
struct Records {
    names: Mutex<HashMap<i64, String>>,
    artists: Mutex<HashMap<i64, Vec<String>>>,
    fail: AtomicBool,
}

impl DownloadRecords for Records {
    fn dirname(&self, gid: i64) -> io::Result<Option<String>> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(io::Error::other("database unavailable"));
        }
        Ok(locked(&self.names).get(&gid).cloned())
    }

    fn put_dirname(&self, gid: i64, dirname: &str) -> io::Result<()> {
        locked(&self.names).insert(gid, dirname.to_owned());
        Ok(())
    }

    fn put_artists(&self, gid: i64, artists: &[String]) -> io::Result<()> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(io::Error::other("database unavailable"));
        }
        locked(&self.artists).insert(gid, artists.to_vec());
        Ok(())
    }
}

fn gallery(gid: i64, title: &str) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id: gid,
        title: title.to_owned(),
        token: "abcdef1234".to_owned(),
        title_japanese: None,
        thumbnail_key: String::new(),
        category: 0,
        posted: String::new(),
        uploader: None,
        disowned: false,
        rating: 4.5,
        rated: false,
        tags: Vec::new(),
        page_count: 3,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language: None,
        favorite_slot: -2,
        favorite_name: None,
        favorite_note: None,
    }
}

fn rig() -> (
    Arc<MemoryStore>,
    Arc<Records>,
    DocumentDownloads<MemoryStore, Records>,
) {
    let store = Arc::new(MemoryStore::default());
    let records = Arc::new(Records::default());
    let downloads = DocumentDownloads::new(Arc::clone(&store), ROOT, Arc::clone(&records));
    (store, records, downloads)
}

#[test]
fn a_missing_directory_is_none_until_created() {
    let (store, records, downloads) = rig();
    let gallery = gallery(7, "A: title?");
    assert!(downloads.directory(&gallery, false).unwrap().is_none());
    assert!(locked(&records.names).is_empty());
    let directory = downloads.directory(&gallery, true).unwrap().unwrap();
    directory.write_file("a.jpg", b"x").unwrap();
    let id = store.find(ROOT, "7-A_ title_").unwrap();
    assert!(store.find(&id, "a.jpg").is_some());
    assert_eq!(locked(&records.names)[&7], "7-A_ title_");
}

#[test]
fn the_stored_name_wins_over_the_title() {
    let (store, records, downloads) = rig();
    downloads.directory(&gallery(7, "first"), true).unwrap();
    let again = DocumentDownloads::new(Arc::clone(&store), ROOT, Arc::clone(&records));
    again.directory(&gallery(7, "second"), true).unwrap();
    assert!(store.find(ROOT, "7-second").is_none());
    assert_eq!(store.children(ROOT).unwrap().len(), 1);
}

#[test]
fn an_existing_directory_is_found_and_recorded() {
    let (store, records, downloads) = rig();
    store.create_directory(ROOT, "9-found").unwrap();
    store.create_file(ROOT, "10-file", "x").unwrap();
    let directory = downloads.directory(&gallery(9, "found"), false).unwrap();
    assert!(directory.is_some());
    assert_eq!(locked(&records.names)[&9], "9-found");
    assert!(
        downloads
            .directory(&gallery(10, "file"), false)
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .children(ROOT)
            .unwrap()
            .iter()
            .any(|entry| entry.kind == Kind::File)
    );
}

#[test]
fn a_directory_is_shared_by_the_gallery() {
    let (store, _, downloads) = rig();
    let first = downloads
        .directory(&gallery(1, "t"), true)
        .unwrap()
        .unwrap();
    first.write_file("a", b"x").unwrap();
    let second = downloads
        .directory(&gallery(1, "t"), false)
        .unwrap()
        .unwrap();
    assert!(second.exists("a").unwrap());
    assert_eq!(store.children(ROOT).unwrap().len(), 1);
}

#[test]
fn a_title_that_leaves_nothing_after_the_id_still_names_a_directory() {
    let (store, _, downloads) = rig();
    downloads.directory(&gallery(5, ""), true).unwrap();
    assert!(store.find(ROOT, "5-").is_some());
}

#[test]
fn a_record_failure_is_an_error() {
    let (_, records, downloads) = rig();
    records.fail.store(true, Ordering::SeqCst);
    assert!(downloads.directory(&gallery(1, "t"), true).is_err());
}

#[test]
fn artists_are_recorded_and_a_failure_is_logged() {
    let (_, records, downloads) = rig();
    downloads.artists_written(3, &["a".to_owned(), "b".to_owned()]);
    assert_eq!(locked(&records.artists)[&3], ["a", "b"]);
    records.fail.store(true, Ordering::SeqCst);
    downloads.artists_written(4, &["c".to_owned()]);
    assert!(!locked(&records.artists).contains_key(&4));
}

#[test]
fn a_revoked_root_is_an_error() {
    let (store, _, downloads) = rig();
    store.revoked.store(true, Ordering::SeqCst);
    let error = downloads.directory(&gallery(1, "t"), true).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn a_gallery_whose_directory_was_deleted_gets_a_new_one() {
    let (store, _, downloads) = rig();
    let first = downloads
        .directory(&gallery(1, "t"), true)
        .unwrap()
        .unwrap();
    first.write_file("a", b"x").unwrap();
    store.delete(&store.find(ROOT, "1-t").unwrap()).unwrap();
    assert!(
        downloads
            .directory(&gallery(1, "t"), false)
            .unwrap()
            .is_none()
    );
    let second = downloads
        .directory(&gallery(1, "t"), true)
        .unwrap()
        .unwrap();
    second.write_file("b", b"y").unwrap();
    assert!(!second.exists("a").unwrap());
    let id = store.find(ROOT, "1-t").unwrap();
    assert!(store.find(&id, "b").is_some());
}

#[test]
fn the_directories_of_several_galleries_are_found_with_one_listing() {
    let (store, _, downloads) = rig();
    for gid in 1..=3 {
        store.create_directory(ROOT, &format!("{gid}-t")).unwrap();
    }
    let listed = store.listings.load(Ordering::SeqCst);
    for gid in 1..=3 {
        assert!(
            downloads
                .directory(&gallery(gid, "t"), false)
                .unwrap()
                .is_some()
        );
    }
    assert_eq!(store.listings.load(Ordering::SeqCst), listed + 1);
}
