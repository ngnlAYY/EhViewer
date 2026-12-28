use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{BlobCache, Downloads, holds_page};
use sha1::{Digest, Sha1};
use zip::write::SimpleFileOptions;

use super::*;
use crate::item::Item;
use crate::testing::{Fixture, add, fixture, summary};

fn token(page: usize) -> String {
    format!("{page:010x}")
}

fn info(gallery_id: i64, tokens: &[(i32, String)]) -> Vec<u8> {
    SpiderInfo {
        gid: gallery_id,
        token: summary(gallery_id, "Title").token,
        pages: 4,
        p_token_map: tokens.iter().cloned().collect(),
        preview_per_page: -1,
    }
    .to_cbor()
}

struct Earlier {
    fixture: Fixture,
    cache: DiskCache,
}

impl Earlier {
    fn new() -> Self {
        let fixture = fixture(&[]);
        let cache = DiskCache::info(fixture.temp.path().join("info")).unwrap();
        Self { fixture, cache }
    }

    /// Lists a download of `gallery_id` with `files` in its directory.
    fn download(&self, gallery_id: i64, files: &[(&str, &[u8])]) -> PathBuf {
        let item = add(&self.fixture.library, gallery_id, "Title", gallery_id);
        let directory = self.fixture.downloads().join(item.dirname.unwrap());
        fs::create_dir_all(&directory).unwrap();
        for (name, data) in files {
            fs::write(directory.join(name), data).unwrap();
        }
        directory
    }

    fn cache_tokens(&self, gallery_id: i64, tokens: &[(i32, String)]) {
        self.cache
            .write(&gallery_id.to_string(), "", &info(gallery_id, tokens))
            .unwrap();
    }

    fn open(&self, versions: &[i64]) -> StoredVersions {
        StoredVersions::open(&self.fixture.library, versions, &self.cache)
    }
}

fn archive(directory: &std::path::Path, gallery_id: i64, pages: &[(&str, &[u8])]) {
    let file = fs::File::create(directory.join(format!("{gallery_id}.cbz"))).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (name, data) in pages {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
}

fn read(stored: &StoredVersions, token: &str) -> Vec<(i64, usize, String, Option<Vec<u8>>)> {
    stored
        .find(token)
        .into_iter()
        .map(|page| {
            let mut data = Vec::new();
            let copied = stored.copy(&page, &mut data).is_ok().then_some(data);
            (page.gallery_id, page.page, page.extension, copied)
        })
        .collect()
}

fn found(
    gallery_id: i64,
    page: usize,
    extension: &str,
    data: &[u8],
) -> (i64, usize, String, Option<Vec<u8>>) {
    (gallery_id, page, extension.to_owned(), Some(data.to_vec()))
}

#[test]
fn pages_are_found_by_token_in_the_order_of_the_versions() {
    let earlier = Earlier::new();
    let tokens = [
        (0, token(7)),
        (1, token(8)),
        (2, token(7)),
        (3, "failed".to_owned()),
    ];
    earlier.download(
        1,
        &[
            (".ehviewer", &info(1, &[(0, token(8))])),
            ("00000001.gif", b"older"),
        ],
    );
    earlier.download(
        2,
        &[
            (".ehviewer", &info(2, &tokens)),
            ("00000001.jpg", b"first"),
            ("00000002.png.tmp", b"partial"),
            ("00000003.png", b"third"),
            ("00000004.jpg", b"fourth"),
        ],
    );
    // Gallery 9 is a version that is not downloaded.
    let stored = earlier.open(&[2, 9, 1]);
    assert!(!stored.is_empty());
    assert_eq!(
        read(&stored, &token(7)),
        [found(2, 0, "jpg", b"first"), found(2, 2, "png", b"third")]
    );
    // Page 2 of gallery 2 has a token and no file; gallery 1 has the token too.
    assert_eq!(read(&stored, &token(8)), [found(1, 0, "gif", b"older")]);
    assert_eq!(stored.find("failed"), []);
    assert_eq!(
        stored.untokened(),
        [Untokened {
            gallery_id: 2,
            token: summary(2, "Title").token,
            pages: vec![3],
        }]
    );
}

#[test]
fn an_archive_is_read_by_page_number_with_the_tokens_of_the_info_cache() {
    let earlier = Earlier::new();
    let directory = earlier.download(1, &[]);
    archive(
        &directory,
        1,
        &[
            ("00000001.jpg", b"one"),
            ("00000002.PNG", b"two"),
            ("ComicInfo.xml", b""),
        ],
    );
    let mut stored = earlier.open(&[1]);
    assert!(!stored.is_empty());
    assert_eq!(stored.find(&token(1)), []);
    assert_eq!(stored.untokened()[0].pages, [0, 1]);
    stored.learn(1, &BTreeMap::from([(1, token(1))]));
    assert_eq!(read(&stored, &token(1)), [found(1, 1, "png", b"two")]);

    earlier.cache_tokens(1, &[(0, token(0))]);
    assert_eq!(
        read(&earlier.open(&[1]), &token(0)),
        [found(1, 0, "jpg", b"one")]
    );
}

#[test]
fn a_download_that_changes_after_the_look_fails_the_page_and_nothing_else() {
    let earlier = Earlier::new();
    let directory = earlier.download(
        1,
        &[
            (".ehviewer", &info(1, &[(0, token(0)), (1, token(1))])),
            ("00000001.jpg", b"one"),
            ("00000002.jpg", b"two"),
        ],
    );
    let stored = earlier.open(&[1]);
    // Archived meanwhile: the files are gone and the archive has the pages.
    archive(&directory, 1, &[("00000001.jpg", b"one")]);
    fs::remove_file(directory.join("00000001.jpg")).unwrap();
    fs::remove_file(directory.join("00000002.jpg")).unwrap();
    assert_eq!(read(&stored, &token(0)), [found(1, 0, "jpg", b"one")]);
    assert_eq!(read(&stored, &token(1)), [(1, 1, "jpg".to_owned(), None)]);
    fs::remove_dir_all(&directory).unwrap();
    assert!(earlier.open(&[1]).is_empty());
}

fn allow(path: &std::path::Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn what_cannot_be_read_of_one_download_leaves_the_others_served() {
    let earlier = Earlier::new();
    let tokens = [(0, token(0)), (1, token(1))];
    let unlisted = earlier.download(1, &[("00000001.jpg", b"one")]);
    earlier.cache_tokens(1, &tokens);
    let guarded = earlier.download(
        2,
        &[
            (".ehviewer", &info(2, &tokens)),
            // No page has the number zero.
            ("00000000.jpg", b"zero"),
            ("00000001.jpg", b"one"),
            ("00000002.jpg", b"two"),
        ],
    );
    // A download whose recorded name is no directory name.
    let gallery = summary(3, "Title");
    let named = Item::new(&gallery, "a/b".to_owned(), None, 3);
    earlier.fixture.library.insert(named).unwrap();
    allow(&unlisted, 0o100);
    let stored = earlier.open(&[3, 1, 2]);
    allow(&unlisted, 0o700);
    assert_eq!(
        read(&stored, &token(0)),
        [found(2, 0, "jpg", b"one")],
        "the unlisted and the misnamed download are left out"
    );
    // A page file that is there and cannot be opened fails with that reason,
    // not as a page that is gone.
    allow(&guarded.join("00000002.jpg"), 0o000);
    let page = &stored.find(&token(1))[0];
    let refused = stored.copy(page, &mut Vec::new());
    assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::PermissionDenied);

    let elsewhere = StoredPage {
        gallery_id: 9,
        page: 0,
        extension: "jpg".to_owned(),
    };
    let copied = stored.copy(&elsewhere, &mut Vec::new());
    assert_eq!(copied.unwrap_err().kind(), io::ErrorKind::NotFound);
}

#[test]
fn learned_tokens_count_for_the_version_they_were_read_from() {
    let earlier = Earlier::new();
    earlier.download(1, &[("00000001.jpg", b"one")]);
    earlier.download(2, &[("00000001.jpg", b"two")]);
    let mut stored = earlier.open(&[1, 2]);
    stored.learn(2, &BTreeMap::from([(0, token(0))]));
    assert_eq!(read(&stored, &token(0)), [found(2, 0, "jpg", b"two")]);
    assert_eq!(stored.untokened().len(), 1);
    assert_eq!(stored.untokened()[0].gallery_id, 1);
}

#[test]
fn a_damaged_archive_holds_no_page() {
    let earlier = Earlier::new();
    earlier.download(1, &[("1.cbz", b"not a zip")]);
    earlier.cache_tokens(1, &[(0, token(0))]);
    let stored = earlier.open(&[1]);
    assert!(stored.is_empty());
    assert_eq!(stored.find(&token(0)), []);
}

#[test]
fn only_the_image_of_the_token_counts_as_an_original() {
    let earlier = Earlier::new();
    let original = ehviewer_net::hex(&Sha1::digest(b"original"))[..10].to_owned();
    earlier.download(
        1,
        &[
            (
                ".ehviewer",
                &info(1, &[(0, original.clone()), (1, token(1))]),
            ),
            ("00000001.jpg", b"original"),
            ("00000002.jpg", b"resample"),
        ],
    );
    let stored = earlier.open(&[1]);
    assert!(holds_page(&stored, &original, true));
    assert!(!holds_page(&stored, &token(1), true));
    assert!(holds_page(&stored, &token(1), false));
    assert!(!holds_page(&stored, &token(2), false));
}

#[test]
fn the_library_offers_the_pages_of_the_versions_its_source_names() {
    let earlier = Earlier::new();
    earlier.download(
        1,
        &[
            (".ehviewer", &info(1, &[(0, token(0))])),
            ("00000001.jpg", b"one"),
        ],
    );
    let gallery = summary(2, "Title");
    let library = &earlier.fixture.library;
    assert!(library.earlier_pages(&gallery).is_none());
    let cache =
        std::sync::Arc::new(DiskCache::info(earlier.fixture.temp.path().join("shared")).unwrap());
    // A gallery is no earlier version of itself.
    library.set_earlier_versions(std::sync::Arc::new(|gid| vec![gid, 1]), cache);
    let pages = library.earlier_pages(&gallery).unwrap();
    assert_eq!(pages.find(&token(0)).len(), 1);
    assert!(library.earlier_pages(&summary(1, "Title")).is_none());
}
