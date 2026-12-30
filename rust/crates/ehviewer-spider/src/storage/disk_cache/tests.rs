use std::fs::File;
use std::time::{Duration, SystemTime};

use ehviewer_locks::Locked;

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
    let prefix = format!("{}.", ehviewer_net::hex(key.as_bytes()));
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
    let cache = DiskCache::images(temp.path(), 640).unwrap();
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
        temp.path().join(format!("{}.zz", ehviewer_net::hex(b"k"))),
        b"x",
    )
    .unwrap();
    std::fs::write(
        temp.path().join(format!("{}.tmp", ehviewer_net::hex(b"k"))),
        b"x",
    )
    .unwrap();
    assert!(!cache.contains("k"));
}

#[test]
fn a_removed_directory_is_made_again() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("c");
    let cache = DiskCache::new(&directory, 1024).unwrap();
    std::fs::remove_dir(&directory).unwrap();
    assert!(!cache.contains("k"));
    assert!(!cache.remove("k"));
    assert!(cache.read("k").unwrap().is_none());
    cache.write("k", "x", b"1").unwrap();
    assert_eq!(cache.read("k").unwrap().unwrap().data, b"1");
    // A write needs no lookup first.
    std::fs::remove_dir_all(&directory).unwrap();
    cache.write("k", "x", b"2").unwrap();
    assert_eq!(cache.read("k").unwrap().unwrap().data, b"2");
    // So does the read that finds an entry gone with the directory.
    std::fs::remove_dir_all(&directory).unwrap();
    assert!(cache.read("k").unwrap().is_none());
    assert!(directory.is_dir());
}

#[test]
fn a_directory_that_cannot_be_made_fails_lookups_and_writes() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("c");
    let cache = DiskCache::new(&directory, 1024).unwrap();
    std::fs::remove_dir(&directory).unwrap();
    std::fs::write(&directory, b"a file").unwrap();
    assert!(cache.read("k").is_err());
    assert!(cache.write("k", "x", b"1").is_err());
}

#[test]
fn reopening_loads_in_memory_index_deduplicates_keys_and_preserves_lru_order() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();

    // Non-entry files, invalid hex, .tmp files, and subdirectories are ignored.
    std::fs::create_dir(dir.join("nested")).unwrap();
    std::fs::write(dir.join("plain"), b"ignored").unwrap();
    std::fs::write(dir.join("zzzz.jpg"), b"bad-hex").unwrap();
    std::fs::write(
        format!("{}/{}.tmp", dir.display(), ehviewer_net::hex(b"tmp")),
        b"tmp",
    )
    .unwrap();

    // Two tags for the same key "dup": older one must be deleted during index load.
    let dup_hex = ehviewer_net::hex(b"dup");
    let old_path = dir.join(format!("{dup_hex}.{}", ehviewer_net::hex(b"old")));
    let new_path = dir.join(format!("{dup_hex}.{}", ehviewer_net::hex(b"new")));
    std::fs::write(&old_path, b"1111").unwrap();
    std::fs::write(&new_path, b"2222").unwrap();
    File::options()
        .write(true)
        .open(&old_path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(200))
        .unwrap();
    File::options()
        .write(true)
        .open(&new_path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(50))
        .unwrap();

    let a_path = dir.join(format!(
        "{}.{}",
        ehviewer_net::hex(b"a"),
        ehviewer_net::hex(b"x")
    ));
    let b_path = dir.join(format!(
        "{}.{}",
        ehviewer_net::hex(b"b"),
        ehviewer_net::hex(b"x")
    ));
    std::fs::write(&a_path, b"aaaa").unwrap();
    std::fs::write(&b_path, b"bbbb").unwrap();
    File::options()
        .write(true)
        .open(&a_path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_mins(2))
        .unwrap();
    File::options()
        .write(true)
        .open(&b_path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(10))
        .unwrap();

    // Capacity 12 holds "dup", "a" and "b", 4 bytes each.
    let cache = DiskCache::new(dir, 12).unwrap();
    assert!(!old_path.exists());
    assert!(new_path.exists());
    assert_eq!(cache.read("dup").unwrap().unwrap().tag, "new");

    // Touch "a" so "b" becomes the oldest unvisited entry, then write "c" (4 bytes).
    assert_eq!(cache.read("a").unwrap().unwrap().data, b"aaaa");
    cache.write("c", "x", b"cccc").unwrap();
    assert!(cache.contains("dup"));
    assert!(cache.contains("a"));
    assert!(!cache.contains("b"));
    assert!(cache.contains("c"));

    std::fs::remove_file(&a_path).unwrap();
    assert!(!cache.contains("a"));
    assert_eq!(cache.read("a").unwrap(), None);
    assert!(cache.find("a").is_none());
}

fn entry_name(key: &str, tag: &str) -> String {
    format!(
        "{}.{}",
        ehviewer_net::hex(key.as_bytes()),
        ehviewer_net::hex(tag.as_bytes())
    )
}

#[test]
fn a_read_only_session_keeps_the_recency_queue_bounded_and_the_order_intact() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 10).unwrap();
    cache.write("a", "x", b"1234").unwrap();
    cache.write("b", "x", b"1234").unwrap();
    for _ in 0..500 {
        cache.read("a").unwrap();
    }
    assert!(cache.state.lock().unwrap().order.len() <= 4 * 2 + 64 + 1);
    cache.write("c", "x", b"1234").unwrap();
    assert!(cache.contains("a"));
    assert!(!cache.contains("b"));
    assert!(cache.contains("c"));
}

#[test]
fn a_write_that_cannot_be_renamed_forgets_the_old_entry_and_leaves_no_file() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("k", "old", b"one").unwrap();
    let blocker = temp.path().join(entry_name("k", "new"));
    std::fs::create_dir(&blocker).unwrap();
    assert!(cache.write("k", "new", b"two").is_err());
    assert!(!cache.contains("k"));
    let names: Vec<_> = std::fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(names, [blocker]);
}

#[test]
fn a_rewrite_that_cannot_be_renamed_leaves_no_file_of_the_old_entry() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("k", "x", b"one").unwrap();
    // The write cannot rename while the index is held, so its scratch file
    // can be taken away first.
    let index = cache.state.locked();
    std::thread::scope(|scope| {
        let write = scope.spawn(|| cache.write("k", "x", b"two"));
        let scratch = loop {
            let found = std::fs::read_dir(temp.path())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| path.extension().is_some_and(|end| end == "tmp"));
            if let Some(found) = found {
                break found;
            }
            assert!(!write.is_finished());
            std::thread::yield_now();
        };
        std::fs::remove_file(scratch).unwrap();
        drop(index);
        assert!(write.join().unwrap().is_err());
    });
    assert!(!cache.contains("k"));
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
}

#[test]
fn replacing_an_entry_whose_file_vanished_records_the_new_one() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("k", "old", b"one").unwrap();
    std::fs::remove_file(temp.path().join(entry_name("k", "old"))).unwrap();
    cache.write("k", "new", b"two").unwrap();
    assert_eq!(cache.read("k").unwrap().unwrap().data, b"two");
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn an_entry_file_that_cannot_be_read_is_an_error() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("k", "x", b"one").unwrap();
    let path = temp.path().join(entry_name("k", "x"));
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(cache.read("k").is_err());
    assert!(!cache.contains("k"));
}

#[test]
fn concurrent_writes_of_one_key_leave_one_consistent_entry() {
    let temp = tempfile::tempdir().unwrap();
    let cache = std::sync::Arc::new(DiskCache::new(temp.path(), 1024).unwrap());
    let writers: Vec<_> = (0..8)
        .map(|number| {
            let cache = std::sync::Arc::clone(&cache);
            std::thread::spawn(move || {
                for round in 0..20 {
                    let tag = format!("t{number}");
                    cache
                        .write("k", &tag, format!("d{number}-{round}").as_bytes())
                        .unwrap();
                    cache.read("k").unwrap();
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }
    let blob = cache.read("k").unwrap().unwrap();
    let number = blob.tag.strip_prefix('t').unwrap();
    assert!(
        String::from_utf8(blob.data)
            .unwrap()
            .starts_with(&format!("d{number}-"))
    );
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}

/// The steps of a read that looks `k` up, finds no file because the entry was
/// removed, and takes the index again after `k` was written once more.
#[test]
fn a_read_that_missed_a_file_keeps_the_entry_written_again_meanwhile() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("k", "x", b"one").unwrap();
    let (looked_up, _) = cache.find("k").unwrap();
    assert!(cache.remove("k"));
    assert!(File::open(temp.path().join(&looked_up)).is_err());
    cache.write("k", "x", b"two").unwrap();
    cache.forget_vanished("k", &looked_up);
    assert_eq!(cache.read("k").unwrap().unwrap().data, b"two");
    assert!(cache.remove("k"));
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
}

#[test]
fn two_caches_over_one_directory_write_through_different_files() {
    let temp = tempfile::tempdir().unwrap();
    let one = DiskCache::new(temp.path(), 1024).unwrap();
    let other = DiskCache::new(temp.path(), 1024).unwrap();
    assert_ne!(one.scratch_path(), other.scratch_path());
    one.write("k", "x", b"one").unwrap();
    other.write("k", "x", b"other").unwrap();
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn a_read_of_a_stale_entry_carries_the_order_of_use_to_the_next_run() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("a", "x", b"1234").unwrap();
    cache.write("b", "x", b"1234").unwrap();
    age(temp.path(), "a", 7200);
    age(temp.path(), "b", 3600);
    let cache = DiskCache::new(temp.path(), 10).unwrap();
    assert_eq!(cache.tag("a").as_deref(), Some("x"));
    assert_eq!(cache.tag("absent"), None);

    let cache = DiskCache::new(temp.path(), 10).unwrap();
    cache.write("c", "x", b"1234").unwrap();
    assert!(cache.contains("a"));
    assert!(!cache.contains("b"));
}

#[test]
fn a_file_left_half_written_is_removed_when_the_cache_opens() {
    let temp = tempfile::tempdir().unwrap();
    let left = temp.path().join("7.tmp");
    std::fs::write(&left, b"half").unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    assert!(!left.exists());
    assert_eq!(cache.read("7").unwrap(), None);
}

#[test]
fn updates_of_one_entry_take_turns() {
    let directory = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(directory.path(), 1 << 20).unwrap();
    std::thread::scope(|threads| {
        for _ in 0..8 {
            threads.spawn(|| {
                for _ in 0..25 {
                    let mut add = |stored: Option<crate::storage::Blob>| {
                        let mut data = stored.map_or_default(|blob| blob.data);
                        data.push(b'x');
                        data
                    };
                    cache.update("7", "", &mut add).unwrap();
                }
            });
        }
    });
    assert_eq!(cache.read("7").unwrap().unwrap().data.len(), 200);
}

#[test]
fn a_cache_opened_with_a_lower_limit_drops_the_least_recently_used() {
    let temp = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(temp.path(), 1024).unwrap();
    cache.write("a", "x", b"1234").unwrap();
    cache.write("b", "x", b"1234").unwrap();
    age(temp.path(), "a", 100);
    age(temp.path(), "b", 50);
    let cache = DiskCache::new(temp.path(), 4).unwrap();
    assert!(!cache.contains("a"));
    assert!(cache.contains("b"));
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}
