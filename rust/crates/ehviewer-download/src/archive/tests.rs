use std::io::{self, Cursor, Read, Seek, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_domain::comic_info::decode_xml;
use ehviewer_domain::contracts::{GalleryTag, GalleryTagGroup, GalleryTagPower, GalleryTagVote};
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::storage::{HostDirectory, HostDownloads, ReadSeek};
use ehviewer_spider::{Directory, Gallery};
use zip::ZipArchive;

use super::{
    Context, Error, archive, archive_name, archived_pages, export_as_cbz, find_archive, page_files,
    page_members, post_archive, prune_pages, restore_archived_pages,
};
use crate::testing::summary;

struct Rig {
    temp: tempfile::TempDir,
    directory: Arc<HostDirectory>,
    downloads: HostDownloads,
    engine: Engine,
}

impl Rig {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        Self {
            directory: Arc::new(HostDirectory::new(temp.path())),
            downloads: HostDownloads::new(temp.path()),
            engine: Engine::new(
                HttpConfig::new("141.0.7390.122"),
                Arc::new(MemoryJar::new()),
            )
            .unwrap(),
            temp,
        }
    }

    fn shared(&self) -> Arc<dyn Directory> {
        self.directory.clone()
    }

    fn context(&self) -> Context<'_> {
        Context {
            engine: &self.engine,
            site: GallerySite::Public,
            downloads: &self.downloads,
        }
    }

    fn pages(&self, count: usize) {
        for index in 0..count {
            self.directory
                .write_file(
                    &format!("{:08}.JPG", index + 1),
                    format!("page-{index}").as_bytes(),
                )
                .unwrap();
        }
    }

    fn entries(&self, name: &str) -> Vec<(String, Vec<u8>)> {
        let mut zip =
            ZipArchive::new(std::fs::File::open(self.temp.path().join(name)).unwrap()).unwrap();
        (0..zip.len())
            .map(|index| {
                let mut entry = zip.by_index(index).unwrap();
                let mut data = Vec::new();
                entry.read_to_end(&mut data).unwrap();
                (entry.name().to_owned(), data)
            })
            .collect()
    }
}

fn gallery(pages: i32) -> Gallery {
    let mut gallery = Gallery {
        summary: summary(42, "Title"),
        tag_groups: Some(vec![GalleryTagGroup {
            namespace: "artist".to_owned(),
            tags: vec![GalleryTag {
                text: "someone".to_owned(),
                power: GalleryTagPower::Solid,
                vote: GalleryTagVote::None,
            }],
        }]),
    };
    gallery.summary.page_count = pages;
    gallery
}

#[tokio::test]
async fn pages_and_comic_info_become_a_cbz_beside_them() {
    let rig = Rig::new();
    rig.pages(3);
    let mut gallery = gallery(3);
    archive(rig.context(), rig.directory.clone(), &mut gallery, 3)
        .await
        .unwrap();
    let entries = rig.entries("42.cbz");
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "00000001.jpg",
            "00000002.jpg",
            "00000003.jpg",
            "ComicInfo.xml"
        ]
    );
    assert_eq!(entries[1].1, b"page-1");
    let comic = decode_xml(&entries[3].1).unwrap();
    assert_eq!(
        (comic.page_count, comic.penciller),
        (3, Some(vec!["someone".to_owned()]))
    );
    assert_eq!(rig.downloads.artists(42), Some(vec!["someone".to_owned()]));
    assert!(!rig.temp.path().join("42.cbz.tmp").exists());
    assert_eq!(
        find_archive(rig.directory.as_ref(), 42).unwrap().as_deref(),
        Some("42.cbz")
    );
}

#[tokio::test]
async fn an_existing_comic_info_keeps_its_content_and_takes_the_page_count() {
    let rig = Rig::new();
    rig.pages(2);
    rig.directory
        .write_file(
            "ComicInfo.xml",
            b"<ComicInfo><Series>Kept</Series><PageCount>9</PageCount></ComicInfo>",
        )
        .unwrap();
    let mut gallery = gallery(2);
    archive(rig.context(), rig.directory.clone(), &mut gallery, 2)
        .await
        .unwrap();
    let comic = decode_xml(&rig.entries("42.cbz")[2].1).unwrap();
    assert_eq!(
        (comic.series.as_deref(), comic.page_count),
        (Some("Kept"), 2)
    );
    assert_eq!(rig.downloads.artists(42), None);

    let before = rig.directory.read_file("ComicInfo.xml").unwrap();
    archive(rig.context(), rig.directory.clone(), &mut gallery, 2)
        .await
        .unwrap();
    assert_eq!(rig.directory.read_file("ComicInfo.xml").unwrap(), before);
}

#[tokio::test]
async fn a_missing_or_unfinished_page_leaves_no_archive() {
    let rig = Rig::new();
    rig.pages(1);
    rig.directory
        .write_file("00000002.jpg.tmp", b"half")
        .unwrap();
    let mut gallery = gallery(2);
    let error = archive(rig.context(), rig.directory.clone(), &mut gallery, 2)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::PageMissing(1)));
    assert!(!rig.temp.path().join("42.cbz").exists());
    assert!(!rig.temp.path().join("42.cbz.tmp").exists());
    assert!(
        matches!(page_files(rig.directory.as_ref(), 1).as_deref(), Ok([name]) if name == "00000001.JPG")
    );
}

#[tokio::test]
async fn an_unusable_page_count_is_refused() {
    let rig = Rig::new();
    let mut gallery = gallery(0);
    for pages in [0, usize::MAX] {
        let error = archive(rig.context(), rig.directory.clone(), &mut gallery, pages)
            .await
            .unwrap_err();
        assert!(matches!(error, Error::Pages(_)), "{error}");
    }
}

#[tokio::test]
async fn an_archive_that_fails_validation_is_not_kept() {
    let rig = Rig::new();
    rig.pages(1);
    rig.directory.write_file("00000001.JPG", b"").unwrap();
    let mut gallery = gallery(1);
    let error = archive(rig.context(), rig.directory.clone(), &mut gallery, 1)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Write(_)), "{error}");
    assert!(!rig.temp.path().join("42.cbz.tmp").exists());
    assert!(super::cbz::validate(rig.directory.as_ref(), "00000001.JPG", 1).is_err());
}

#[test]
fn archives_are_found_by_either_name() {
    let rig = Rig::new();
    assert_eq!(find_archive(rig.directory.as_ref(), 7).unwrap(), None);
    rig.directory.write_file("7.zip", b"z").unwrap();
    assert_eq!(
        find_archive(rig.directory.as_ref(), 7).unwrap().as_deref(),
        Some("7.zip")
    );
    rig.directory.write_file("7.cbz", b"c").unwrap();
    assert_eq!(
        find_archive(rig.directory.as_ref(), 7).unwrap().as_deref(),
        Some("7.cbz")
    );
    assert_eq!(archive_name(7), "7.cbz");
}

#[test]
fn an_archived_directory_loses_its_pages_and_metadata_file_only() {
    let rig = Rig::new();
    rig.pages(2);
    for name in [
        "ComicInfo.xml",
        ".ehviewer",
        "42.cbz",
        "00000003.jpg.tmp",
        "notes.txt",
        "0000000a.jpg",
    ] {
        rig.directory.write_file(name, b"x").unwrap();
    }
    assert!(!post_archive(rig.directory.as_ref(), 42, false).unwrap());
    assert!(!post_archive(rig.directory.as_ref(), 41, true).unwrap());
    assert!(post_archive(rig.directory.as_ref(), 42, true).unwrap());
    let mut left = rig.directory.names().unwrap();
    left.sort();
    assert_eq!(
        left,
        [
            "00000003.jpg.tmp",
            "0000000a.jpg",
            "42.cbz",
            "ComicInfo.xml",
            "notes.txt"
        ]
    );
}

#[tokio::test]
async fn archived_pages_are_inspected_restored_and_corruption_is_refused() {
    let rig = Rig::new();
    assert_eq!(archived_pages(rig.directory.as_ref(), 42).unwrap(), None);
    assert_eq!(
        restore_archived_pages(rig.directory.as_ref(), 42, 2).unwrap(),
        None
    );
    rig.pages(2);
    let mut gallery = gallery(2);
    archive(rig.context(), rig.directory.clone(), &mut gallery, 2)
        .await
        .unwrap();
    assert_eq!(archived_pages(rig.directory.as_ref(), 42).unwrap(), Some(2));
    rig.directory.delete("00000001.JPG").unwrap();
    rig.directory.delete("00000002.JPG").unwrap();
    assert_eq!(
        restore_archived_pages(rig.directory.as_ref(), 42, 1).unwrap(),
        Some(1)
    );
    assert!(rig.directory.exists("00000001.jpg").unwrap());
    assert!(!rig.directory.exists("00000002.jpg").unwrap());
    assert_eq!(
        restore_archived_pages(rig.directory.as_ref(), 42, 2).unwrap(),
        Some(2)
    );
    assert_eq!(rig.directory.read_file("00000001.jpg").unwrap(), b"page-0");
    assert_eq!(rig.directory.read_file("00000002.jpg").unwrap(), b"page-1");

    let mut bytes = std::fs::read(rig.temp.path().join("42.cbz")).unwrap();
    let at = bytes
        .windows(6)
        .position(|window| window == b"page-0")
        .unwrap();
    bytes[at] ^= 1;
    rig.directory.write_file("42.cbz", &bytes).unwrap();
    assert_eq!(archived_pages(rig.directory.as_ref(), 42).unwrap(), Some(2));
    assert!(matches!(
        restore_archived_pages(rig.directory.as_ref(), 42, 2),
        Err(Error::Zip(_))
    ));
    assert!(!rig.directory.exists("00000001.jpg.tmp").unwrap());

    rig.directory.write_file("42.cbz", b"not a zip").unwrap();
    assert!(matches!(
        archived_pages(rig.directory.as_ref(), 42),
        Err(Error::Zip(_))
    ));
    assert!(matches!(
        restore_archived_pages(rig.directory.as_ref(), 42, 2),
        Err(Error::Zip(_))
    ));
}

#[test]
fn page_members_keep_only_sorted_named_pages() {
    use ehviewer_archive::production_zip::ZipMember;
    let member = |name: &str, regular: bool, encrypted: bool| ZipMember {
        index: 0,
        name: name.to_owned(),
        raw_name: name.into(),
        size: 1,
        regular,
        encrypted,
    };
    let members = [
        member("00000002.jpg", true, false),
        member("00000001.JPG", true, false),
        member("dir/00000003.png", true, false),
        member("00000000.jpg", true, false),
        member("0000000.jpg", true, false),
        member("0000000a.jpg", true, false),
        member("00000003.", true, false),
        member("00000003.this_extension_is_too_long", true, false),
        member("00000003.j-g", true, false),
        member("ComicInfo.xml", true, false),
        member("00000003.jpg", false, false),
        member("00000004.jpg", true, true),
    ];
    let pages = page_members(&members).unwrap();
    assert_eq!(
        pages
            .iter()
            .map(|(index, extension, _)| (*index, extension.as_str()))
            .collect::<Vec<_>>(),
        [(0, "jpg"), (1, "jpg")]
    );
    assert!(matches!(
        page_members(&[member("00000002.jpg", true, false)]),
        Err(Error::Io(_))
    ));
}

#[test]
fn pruning_removes_only_page_files_from_the_given_index_on() {
    let rig = Rig::new();
    for name in [
        "00000001.jpg",
        "00000002.png",
        "00000003.jpg",
        "00000004.jpg.tmp",
        "0000000.jpg",
        "0000000a.jpg",
        "00000005.",
        "00000006",
        "notes.txt",
        "ComicInfo.xml",
    ] {
        rig.directory.write_file(name, b"x").unwrap();
    }
    prune_pages(rig.directory.as_ref(), 2).unwrap();
    let mut left = rig.directory.names().unwrap();
    left.sort();
    assert_eq!(
        left,
        [
            "0000000.jpg",
            "00000001.jpg",
            "00000002.png",
            "00000005.",
            "00000006",
            "0000000a.jpg",
            "ComicInfo.xml",
            "notes.txt"
        ]
    );
}

#[test]
fn page_files_are_recognised_by_their_names() {
    for (name, expected) in [
        ("00000001.jpg", true),
        ("12345678.webp", true),
        ("00000001.a_c", true),
        // The archive of a gallery whose identifier has eight digits.
        ("12345678.cbz", false),
        ("12345678.zip", false),
        ("00000001.jp", false),
        ("00000001.jpeg2", false),
        ("0000001.jpg", false),
        ("000000010.jpg", false),
        ("0000000a.jpg", false),
        ("00000001.jpg.tmp", false),
        ("00000001", false),
        ("00000001.j-g", false),
    ] {
        assert_eq!(super::cbz::is_page_file(name), expected, "{name}");
    }
}

/// A directory that lists a crowd of files and holds nothing.
struct Crowd(usize);

impl Directory for Crowd {
    fn names(&self) -> io::Result<Vec<String>> {
        Ok(vec!["x".to_owned(); self.0])
    }
    fn exists(&self, _: &str) -> io::Result<bool> {
        Ok(true)
    }
    fn open(&self, _: &str) -> io::Result<Box<dyn Read + Send>> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn open_seekable(&self, _: &str) -> io::Result<Box<dyn ReadSeek>> {
        Ok(Box::new(Cursor::new(Vec::new())))
    }
    fn create(&self, _: &str) -> io::Result<Box<dyn Write + Send>> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn rename(&self, _: &str, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn delete(&self, _: &str) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_crowded_directory_is_not_cleaned_up() {
    assert!(matches!(
        post_archive(&Crowd(100_001), 1, true),
        Err(Error::TooManyFiles)
    ));
    assert!(post_archive(&Crowd(100_000), 1, true).unwrap());
}

#[tokio::test]
async fn a_directory_that_refuses_files_fails_the_archive() {
    let rig = Rig::new();
    let mut gallery = gallery(1);
    let error = archive(rig.context(), Arc::new(Crowd(0)), &mut gallery, 1)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error}");
    let mut seekable = Crowd(0).open_seekable("x").unwrap();
    seekable.seek(io::SeekFrom::Start(0)).unwrap();
}

#[tokio::test]
async fn an_export_copies_the_archive_or_archives_the_pages_on_the_way() {
    let rig = Rig::new();
    rig.pages(2);
    let mut gallery = gallery(2);
    let mut out = Vec::new();
    export_as_cbz(rig.context(), &rig.shared(), &mut gallery, &mut out)
        .await
        .unwrap();
    let names: Vec<String> = ZipArchive::new(Cursor::new(out))
        .unwrap()
        .file_names()
        .map(str::to_owned)
        .collect();
    assert_eq!(names, ["00000001.jpg", "00000002.jpg", "ComicInfo.xml"]);

    rig.directory.write_file("42.cbz", b"the archive").unwrap();
    let mut copy = Vec::new();
    export_as_cbz(rig.context(), &rig.shared(), &mut gallery, &mut copy)
        .await
        .unwrap();
    assert_eq!(copy, b"the archive");
}

#[tokio::test]
async fn an_export_takes_its_page_count_from_comic_info_when_the_gallery_has_none() {
    let rig = Rig::new();
    rig.pages(2);
    rig.directory
        .write_file(
            "ComicInfo.xml",
            b"<ComicInfo><PageCount>2</PageCount></ComicInfo>",
        )
        .unwrap();
    let mut gallery = gallery(0);
    let mut out = Vec::new();
    export_as_cbz(rig.context(), &rig.shared(), &mut gallery, &mut out)
        .await
        .unwrap();
    assert_eq!(gallery.summary.page_count, 2);
    assert_eq!(ZipArchive::new(Cursor::new(out)).unwrap().len(), 3);

    rig.directory.delete("ComicInfo.xml").unwrap();
    let mut empty = Gallery {
        summary: summary(42, "Title"),
        tag_groups: None,
    };
    empty.summary.page_count = 0;
    let error = export_as_cbz(rig.context(), &rig.shared(), &mut empty, &mut Vec::new())
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Pages(_)), "{error}");
}

#[test]
fn every_archive_error_has_a_message() {
    let errors = [
        Error::PageMissing(3),
        Error::Pages(ehviewer_domain::comic_info_policy::Error::InvalidPages),
        Error::Xml(ehviewer_domain::comic_info::InvalidXml),
        Error::Write(ehviewer_archive::writer::CbzWriteError::InvalidExpectedImageCount),
        Error::Validate(ehviewer_archive::CbzValidationError::InvalidExpectedImageCount),
        Error::Zip(ehviewer_archive::production_zip::ProductionZipError::Limit),
        Error::from(io::Error::other("disk")),
        Error::TooManyFiles,
        Error::Interrupted,
    ];
    assert!(errors.iter().all(|error| !error.to_string().is_empty()));
}

#[test]
fn comic_info_is_written_into_the_made_download_directory() {
    let rig = Rig::new();
    let gallery = gallery(3);
    super::write_comic_info(&rig.downloads, GallerySite::Public, &gallery).unwrap();
    let bytes = std::fs::read(rig.temp.path().join("42-Title").join("ComicInfo.xml")).unwrap();
    let comic = decode_xml(&bytes).unwrap();
    assert_eq!(
        (comic.page_count, comic.penciller),
        (3, Some(vec!["someone".to_owned()]))
    );
    assert_eq!(rig.downloads.artists(42), Some(vec!["someone".to_owned()]));
}

#[test]
fn comic_info_of_a_gallery_without_a_directory_is_not_written() {
    struct Nowhere;
    impl ehviewer_spider::Downloads for Nowhere {
        fn directory(
            &self,
            _: &ehviewer_domain::contracts::GalleryItemSummary,
            _: bool,
        ) -> io::Result<Option<Arc<dyn Directory>>> {
            Ok(None)
        }
        fn artists_written(&self, _: i64, _: &[String]) {
            panic!("nothing was written");
        }
    }
    super::write_comic_info(&Nowhere, GallerySite::Public, &gallery(3)).unwrap();
}

#[test]
fn comic_info_that_cannot_be_stored_is_an_error() {
    let rig = Rig::new();
    std::fs::write(rig.temp.path().join("42-Title"), b"a file").unwrap();
    let written = super::write_comic_info(&rig.downloads, GallerySite::Public, &gallery(3));
    assert!(matches!(written, Err(Error::Io(_))));
}

#[test]
fn page_and_metadata_files_are_open_one_at_a_time() {
    let rig = Rig::new();
    rig.pages(3);
    rig.directory
        .write_file("ComicInfo.xml", b"<ComicInfo/>")
        .unwrap();
    let watched = Watched::new(rig.directory.clone(), None);
    let mut out = Vec::new();
    super::cbz::write(&watched, &mut out, 3).unwrap();
    assert_eq!(watched.most.load(Ordering::SeqCst), 1);
    assert_eq!(watched.open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn an_archive_that_is_dropped_and_then_fails_leaves_no_partial_file() {
    let rig = Rig::new();
    rig.pages(1);
    let (entered, mut entering) = tokio::sync::mpsc::unbounded_channel();
    let (release, released) = std::sync::mpsc::channel();
    let watched = Watched::new(rig.directory.clone(), Some((entered, released)));
    let mut subject = gallery(1);
    tokio::select! {
        _ = archive(rig.context(), Arc::new(watched), &mut subject, 1) => {
            panic!("the archive waits to be written");
        }
        _ = entering.recv() => {}
    }
    assert!(rig.directory.exists("42.cbz.tmp").unwrap());
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while rig.directory.exists("42.cbz.tmp").unwrap() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("deleted");
}

#[tokio::test]
async fn an_archive_that_does_not_reach_the_device_is_not_kept() {
    let rig = Rig::new();
    rig.pages(1);
    let mut watched = Watched::new(rig.directory.clone(), None);
    watched.unsynced = true;
    let error = archive(rig.context(), Arc::new(watched), &mut gallery(1), 1)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error}");
    assert!(!rig.directory.exists("42.cbz").unwrap());
    assert!(!rig.directory.exists("42.cbz.tmp").unwrap());
}

type Gate = (
    tokio::sync::mpsc::UnboundedSender<()>,
    std::sync::mpsc::Receiver<()>,
);

/// A directory that counts the files open for reading. With a gate, the
/// archive it creates waits there and then refuses every byte.
struct Watched {
    inner: Arc<HostDirectory>,
    open: Arc<AtomicUsize>,
    most: AtomicUsize,
    gate: Option<std::sync::Mutex<Gate>>,
    /// No file reaches the device.
    unsynced: bool,
}

impl Watched {
    fn new(inner: Arc<HostDirectory>, gate: Option<Gate>) -> Self {
        Self {
            inner,
            open: Arc::default(),
            most: AtomicUsize::new(0),
            gate: gate.map(std::sync::Mutex::new),
            unsynced: false,
        }
    }
}

struct Counted(Box<dyn Read + Send>, Arc<AtomicUsize>);

impl Read for Counted {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.1.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Refused;

impl Write for Refused {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::StorageFull.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Directory for Watched {
    fn names(&self) -> io::Result<Vec<String>> {
        self.inner.names()
    }
    fn exists(&self, name: &str) -> io::Result<bool> {
        self.inner.exists(name)
    }
    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>> {
        let file = self.inner.open(name)?;
        let now = self.open.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        Ok(Box::new(Counted(file, Arc::clone(&self.open))))
    }
    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>> {
        self.inner.open_seekable(name)
    }
    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>> {
        let file = self.inner.create(name)?;
        let Some(gate) = self.gate.as_ref().filter(|_| name == "42.cbz.tmp") else {
            return Ok(file);
        };
        let gate = gate.lock().unwrap();
        let _ = gate.0.send(());
        let _ = gate.1.recv_timeout(Duration::from_secs(10));
        Ok(Box::new(Refused))
    }
    fn sync(&self, name: &str) -> io::Result<()> {
        if self.unsynced {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.inner.sync(name)
    }
    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        self.inner.rename(from, to)
    }
    fn delete(&self, name: &str) -> io::Result<()> {
        self.inner.delete(name)
    }
}
