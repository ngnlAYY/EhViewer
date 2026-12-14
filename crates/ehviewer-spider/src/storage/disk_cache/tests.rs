use std::fs::File;
use std::time::{Duration, SystemTime};

use super::DiskCache;
use crate::storage::BlobCache;

#[test]
fn a_blob_is_stored_read_and_removed() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path().join("cache"), 1024).unwrap();
    assert!(!cache.contains("image:1:0"));
    assert_eq!(cache.read("image:1:0").unwrap(), None);
    cache.write("image:1:0", "jpg", b"data").unwrap();
    assert!(cache.contains("image:1:0"));
    let blob = cache.read("image:1:0").unwrap().unwrap();
    assert_eq!(
        (blob.tag.as_str(), blob.data.as_slice()),
        ("jpg", &b"data"[..])
    );
    assert!(cache.remove("image:1:0"));
    assert!(!cache.remove("image:1:0"));
    assert!(!cache.contains("image:1:0"));
}

#[test]
fn a_write_replaces_the_entry_of_the_key() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("k", "jpg", b"one").unwrap();
    cache.write("k", "png", b"two").unwrap();
    let blob = cache.read("k").unwrap().unwrap();
    assert_eq!(
        (blob.tag.as_str(), blob.data.as_slice()),
        ("png", &b"two"[..])
    );
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn an_empty_tag_is_kept() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::info(temp.path()).unwrap();
    cache.write("42", "", b"x").unwrap();
    assert_eq!(cache.read("42").unwrap().unwrap().tag, "");
}

fn age(directory: &std::path::Path, key: &str, seconds: u64) {
    let prefix = format!("{}.", crate::hex::encode(key.as_bytes()));
    for entry in std::fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let file = File::options().write(true).open(entry.path()).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(seconds))
                .unwrap();
        }
    }
}

#[test]
fn the_least_recently_used_entries_go_when_the_limit_is_passed() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 10).unwrap();
    cache.write("a", "x", b"1234").unwrap();
    cache.write("b", "x", b"1234").unwrap();
    age(temp.path(), "a", 100);
    age(temp.path(), "b", 50);
    // Reading a makes it the most recent.
    cache.read("a").unwrap();
    cache.write("c", "x", b"1234").unwrap();
    assert!(cache.contains("a"));
    assert!(!cache.contains("b"));
    assert!(cache.contains("c"));
}

#[test]
fn an_entry_larger_than_the_limit_is_not_kept() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 3).unwrap();
    cache.write("big", "x", b"12345").unwrap();
    assert!(!cache.contains("big"));
}

#[test]
fn the_image_limit_follows_the_configured_size_within_its_range() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::images(temp.path(), 1).unwrap();
    assert_eq!(cache.max_bytes, 320 * 1024 * 1024);
    let cache = DiskCache::images(temp.path(), super::DEFAULT_READ_CACHE_MIB).unwrap();
    assert_eq!(cache.max_bytes, 640 * 1024 * 1024);
    let cache = DiskCache::images(temp.path(), 1_000_000).unwrap();
    assert_eq!(cache.max_bytes, 5120 * 1024 * 1024);
    assert_eq!(
        DiskCache::info(temp.path()).unwrap().max_bytes,
        20 * 1024 * 1024
    );
}

#[test]
fn files_that_are_not_entries_are_ignored() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    std::fs::write(
        temp.path().join(format!("{}.zz", crate::hex::encode(b"k"))),
        b"x",
    )
    .unwrap();
    std::fs::write(
        temp.path()
            .join(format!("{}.tmp", crate::hex::encode(b"k"))),
        b"x",
    )
    .unwrap();
    assert!(!cache.contains("k"));
}

#[test]
fn a_missing_directory_fails_every_lookup_quietly() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path().join("c"), 1024).unwrap();
    std::fs::remove_dir(temp.path().join("c")).unwrap();
    assert!(!cache.contains("k"));
    assert!(!cache.remove("k"));
    assert!(cache.read("k").is_err());
    assert!(cache.write("k", "x", b"1").is_err());
}
