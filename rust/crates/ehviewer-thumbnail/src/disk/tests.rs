use ehviewer_spider::storage::DiskCache;

use super::*;

fn disk() -> (tempfile::TempDir, Disk) {
    let directory = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(directory.path().join("thumb"), 1 << 20).unwrap();
    (directory, Disk::new(Arc::new(cache)))
}

#[test]
fn a_success_is_read_back_as_an_image() {
    let (_directory, disk) = disk();
    disk.write("key", 200, b"bytes").unwrap();
    assert_eq!(
        disk.read("key").unwrap(),
        Some(Stored::Image(b"bytes".to_vec()))
    );
    assert_eq!(disk.read_data("key").unwrap(), Some(b"bytes".to_vec()));
}

#[test]
fn an_entry_is_contained_once_written() {
    let (_directory, disk) = disk();
    assert!(!disk.contains("key"));
    disk.write("key", 404, b"").unwrap();
    assert!(disk.contains("key"));
}

#[test]
fn a_cached_failure_is_read_back_as_its_status() {
    let (_directory, disk) = disk();
    disk.write("key", 404, b"").unwrap();
    assert_eq!(disk.read("key").unwrap(), Some(Stored::Failure(404)));
}

#[test]
fn a_missing_key_is_no_entry() {
    let (_directory, disk) = disk();
    assert_eq!(disk.read("key").unwrap(), None);
    assert_eq!(disk.read_data("key").unwrap(), None);
}

#[test]
fn an_entry_without_a_status_tag_is_no_entry() {
    let (_directory, disk) = disk();
    disk.cache.write(&name("key"), "jpg", b"bytes").unwrap();
    assert_eq!(disk.read("key").unwrap(), None);
}

#[test]
fn a_long_key_still_fits_a_file_name() {
    let (_directory, disk) = disk();
    let key = "k".repeat(4000);
    disk.write(&key, 200, b"x").unwrap();
    assert_eq!(disk.read(&key).unwrap(), Some(Stored::Image(b"x".to_vec())));
    assert_eq!(name(&key).len(), 40);
}

#[test]
fn success_and_the_default_cacheable_failures_are_stored() {
    for status in [200, 204, 299, 300, 301, 404, 405, 410, 414, 501] {
        assert!(is_cacheable(status), "{status}");
    }
    for status in [199, 302, 304, 400, 403, 429, 500, 503] {
        assert!(!is_cacheable(status), "{status}");
    }
}
