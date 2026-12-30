use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind};
use ehviewer_domain::spider_info::SpiderInfo;

use super::*;
use crate::storage::Blob;
use crate::testing::{Flaky, MemoryCache};

fn info() -> SpiderInfo {
    SpiderInfo {
        gid: 7,
        token: "0123456789".to_owned(),
        pages: 3,
        p_token_map: BTreeMap::from([(0, "a".to_owned())]),
        preview_per_page: -1,
    }
}

fn preview(position: i32, token: &str) -> GalleryPreview {
    GalleryPreview {
        kind: GalleryPreviewKind::V1,
        url: String::new(),
        position,
        page_token: token.to_owned(),
        offset_x: None,
        clip_width: None,
        clip_height: None,
    }
}

#[test]
fn the_metadata_file_round_trips_through_the_directory() {
    let temp = tempfile::tempdir().unwrap();
    let directory = Flaky::new(temp.path());
    assert_eq!(read_directory(directory.as_ref(), 7, "0123456789"), None);
    write_directory(directory.as_ref(), &info()).unwrap();
    assert_eq!(
        read_directory(directory.as_ref(), 7, "0123456789"),
        Some(info())
    );
}

#[test]
fn a_file_of_another_gallery_is_not_read() {
    let temp = tempfile::tempdir().unwrap();
    let directory = Flaky::new(temp.path());
    write_directory(directory.as_ref(), &info()).unwrap();
    assert_eq!(read_directory(directory.as_ref(), 8, "0123456789"), None);
    assert_eq!(read_directory(directory.as_ref(), 7, "other"), None);
}

#[test]
fn the_text_form_is_read_from_a_directory() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(
        temp.path().join(FILE_NAME),
        "v2\n0\n7\n0123456789\nread\n1\n-1\n3\n0 a\n",
    )
    .unwrap();
    let directory = Flaky::new(temp.path());
    assert_eq!(
        read_directory(directory.as_ref(), 7, "0123456789"),
        Some(info())
    );
}

#[test]
fn an_empty_oversized_or_unreadable_file_is_no_metadata() {
    let temp = tempfile::tempdir().unwrap();
    let directory = Flaky::new(temp.path());
    let path = temp.path().join(FILE_NAME);
    std::fs::write(&path, b"").unwrap();
    assert_eq!(read_directory(directory.as_ref(), 7, "0123456789"), None);
    std::fs::write(&path, b"not metadata").unwrap();
    assert_eq!(read_directory(directory.as_ref(), 7, "0123456789"), None);
    std::fs::write(&path, vec![b'a'; 512 * 1024 + 1]).unwrap();
    assert_eq!(read_directory(directory.as_ref(), 7, "0123456789"), None);
    write_directory(directory.as_ref(), &info()).unwrap();
    directory.fail_open.store(true, Ordering::SeqCst);
    assert_eq!(read_directory(directory.as_ref(), 7, "0123456789"), None);
}

#[test]
fn the_cache_holds_the_metadata_of_a_gallery() {
    let cache = MemoryCache::default();
    assert_eq!(read_cache(&cache, 7, "0123456789"), None);
    write_cache(&cache, &info());
    assert_eq!(read_cache(&cache, 7, "0123456789"), Some(info()));
    assert_eq!(read_cache(&cache, 7, "other"), None);
}

#[test]
fn the_cache_does_not_read_the_text_form_and_survives_failures() {
    let cache = MemoryCache::default();
    cache
        .write("7", "", b"v2\n0\n7\n0123456789\nread\n1\n-1\n3\n")
        .unwrap();
    assert_eq!(read_cache(&cache, 7, "0123456789"), None);
    cache.fail_reads.store(true, Ordering::SeqCst);
    assert_eq!(read_cache(&cache, 7, "0123456789"), None);
    cache.fail_writes.store(true, Ordering::SeqCst);
    write_cache(&cache, &info());
    assert_eq!(MemoryCache::default().read("7").unwrap(), None::<Blob>);
}

#[test]
fn previews_fill_the_token_map_and_the_preview_size() {
    let mut info = info();
    let previews = [preview(0, "t0"), preview(1, ""), preview(2, "t2")];
    apply_previews(&mut info, 0, &previews).unwrap();
    assert_eq!(info.preview_per_page, 3);
    assert_eq!(
        info.p_token_map,
        BTreeMap::from([(0, "t0".to_owned()), (2, "t2".to_owned())])
    );
    assert_eq!(preview_index(&info, 7), 2);
}

#[test]
fn an_empty_later_preview_page_is_invalid() {
    let mut info = info();
    assert!(apply_previews(&mut info, 1, &[]).is_err());
}

#[test]
fn a_metadata_file_that_is_not_written_in_full_keeps_the_old_one() {
    let temp = tempfile::tempdir().unwrap();
    let directory = Flaky::new(temp.path());
    write_directory(directory.as_ref(), &info()).unwrap();
    let mut newer = info();
    newer.pages = 4;
    directory.fail_write.store(true, Ordering::SeqCst);
    assert!(write_directory(directory.as_ref(), &newer).is_err());
    assert_eq!(
        read_directory(directory.as_ref(), 7, "0123456789"),
        Some(info())
    );
    assert_eq!(directory.names().unwrap(), [FILE_NAME]);
}
