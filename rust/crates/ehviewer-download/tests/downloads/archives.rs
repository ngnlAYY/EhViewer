//! Archives and exports of downloads.

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::archive::{self, Context};
use ehviewer_download::{HostLocation, Location};
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::storage::ReadSeek;
use ehviewer_spider::{Directory, Gallery, Mode};
use ehviewer_testing::Reply;
use ehviewer_testing::site::{GID, Site, image_bytes, preview_html};
use zip::ZipArchive;

use crate::rig::{Rig, ended, gallery};

fn archiving() -> [(&'static str, Value); 1] {
    [("save_as_cbz", Value::Boolean(true))]
}

fn entries(bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|index| {
            let mut file = zip.by_index(index).expect("entry");
            let mut body = Vec::new();
            file.read_to_end(&mut body).expect("read");
            (file.name().to_owned(), body)
        })
        .collect()
}

async fn cleaned(rig: &Rig) {
    let wait = async {
        while rig.dir(GID).join(".ehviewer").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("cleaned");
}

#[tokio::test]
async fn a_download_is_archived_and_its_pages_are_removed() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    rig.idle().await;
    cleaned(&rig).await;
    let names = std::fs::read_dir(rig.dir(GID))
        .expect("directory")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert!(names.contains("42.cbz"));
    assert!(!names.contains("00000001.jpg"));
    let entries = entries(std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive"));
    let listed: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert!(listed.contains(&"ComicInfo.xml"));
    assert_eq!(listed.len(), 3);
    let first = entries
        .iter()
        .find(|(name, _)| name.ends_with("jpg"))
        .expect("page");
    assert_eq!(first.1, image_bytes(0));
}

#[tokio::test]
async fn pages_a_reader_shares_are_removed_once_the_reader_lets_go() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let read = rig
        .registry
        .obtain(
            Gallery {
                summary: gallery(GID, 2),
                tag_groups: None,
            },
            Mode::Read,
        )
        .expect("read");
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    assert!(rig.dir(GID).join("00000001.jpg").exists());

    rig.registry
        .release(&read, Mode::Read, false)
        .await
        .expect("release");
    cleaned(&rig).await;
    assert!(!rig.dir(GID).join("00000001.jpg").exists());
    assert!(rig.dir(GID).join("42.cbz").exists());
}

#[tokio::test]
async fn an_archived_download_updates_only_the_added_pages() {
    let total = Arc::new(AtomicUsize::new(2));
    let mut site = Site::new(2);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    let rig = Rig::with(&site, &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;

    total.store(4, Ordering::SeqCst);
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("update");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!(item.gallery.pages, 4);
    rig.idle().await;
    cleaned(&rig).await;
    let images: Vec<String> = rig
        .server
        .requests()
        .into_iter()
        .filter(|request| request.path().starts_with("/img/"))
        .map(|request| request.path().to_owned())
        .collect();
    assert_eq!(images.len(), 4);
    assert_eq!(
        images
            .iter()
            .filter(|path| path.ends_with("/0.jpg") || path.ends_with("/1.jpg"))
            .count(),
        2
    );
    let entries = entries(std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive"));
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "00000001.jpg",
            "00000002.jpg",
            "00000003.jpg",
            "00000004.jpg",
            "ComicInfo.xml"
        ]
    );
    assert_eq!(entries[3].1, image_bytes(3));
    assert!(String::from_utf8_lossy(&entries[4].1).contains("<PageCount>4</PageCount>"));
}

/// An archive of two pages of a gallery that then has four, whose fourth image
/// is answered by `last`.
async fn outgrown_archive(last: fn() -> Reply) -> Rig {
    let total = Arc::new(AtomicUsize::new(2));
    let mut site = Site::new(2);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    site.image = Arc::new(move |index, _| {
        if index == 3 {
            last()
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    let rig = Rig::with(&site, &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    total.store(4, Ordering::SeqCst);
    rig
}

/// The update left the old archive and the page it added.
fn assert_added_page_kept(rig: &Rig) {
    assert_eq!(
        std::fs::read(rig.dir(GID).join("00000003.jpg")).expect("added page"),
        image_bytes(2)
    );
    let entries = entries(std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive"));
    let pages = entries.iter().filter(|(name, _)| name != "ComicInfo.xml");
    assert_eq!(pages.count(), 2);
}

#[tokio::test]
async fn a_failed_archive_update_keeps_the_pages_it_added() {
    let rig = outgrown_archive(|| Reply::status(503, "down")).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("update");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
    assert_added_page_kept(&rig);
}

#[tokio::test]
async fn a_stopped_archive_update_keeps_the_pages_it_added() {
    let rig = outgrown_archive(|| Reply::ok(image_bytes(3)).after(Duration::from_secs(30))).await;
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("update");
    let added = async {
        while !rig.dir(GID).join("00000003.jpg").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), added)
        .await
        .expect("third page");
    rig.manager.stop_download(GID).await.expect("stop");
    rig.idle().await;
    assert_added_page_kept(&rig);
}

#[tokio::test]
async fn an_archived_download_drops_removed_pages_without_the_network() {
    let total = Arc::new(AtomicUsize::new(3));
    let mut site = Site::new(3);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    let rig = Rig::with(&site, &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    let images = rig
        .server
        .requests()
        .into_iter()
        .filter(|request| request.path().starts_with("/img/"))
        .count();
    assert_eq!(images, 3);

    total.store(1, Ordering::SeqCst);
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("update");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!(item.gallery.pages, 1);
    rig.idle().await;
    cleaned(&rig).await;
    assert_eq!(
        rig.server
            .requests()
            .into_iter()
            .filter(|request| request.path().starts_with("/img/"))
            .count(),
        images
    );
    let entries = entries(std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive"));
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["00000001.jpg", "ComicInfo.xml"]);
    assert_eq!(entries[0].1, image_bytes(0));
    assert!(String::from_utf8_lossy(&entries[1].1).contains("<PageCount>1</PageCount>"));
}

#[tokio::test]
async fn an_archived_download_finishes_again_without_the_network() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    let before = rig.server.requests().len();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("again");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    rig.idle().await;
    assert_eq!(rig.server.requests().len(), before);
}

#[tokio::test]
async fn an_unreadable_archive_fails_the_update() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    std::fs::write(rig.dir(GID).join("42.cbz"), b"not a zip").expect("corrupt archive");
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("update");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn a_start_of_an_archived_gallery_removes_the_pages_left_beside_it() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    // As a process that ends between the archive and the cleanup leaves it.
    let page = rig.dir(GID).join("00000001.jpg");
    std::fs::write(&page, image_bytes(0)).expect("page");
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("again");
    ended(&mut events, GID).await;
    rig.idle().await;
    assert!(!page.exists());
    assert!(rig.dir(GID).join("42.cbz").exists());
}

#[tokio::test]
async fn a_restore_that_fails_fails_the_update() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    let mut bytes = std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive");
    let at = bytes
        .windows(7)
        .position(|window| window == b"image-0")
        .expect("page bytes");
    bytes[at] ^= 1;
    std::fs::write(rig.dir(GID).join("42.cbz"), &bytes).expect("corrupt page");
    rig.manager
        .start_download(&gallery(GID, 4), None)
        .await
        .expect("update");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

/// The host location, where the first opening of the first page's file finds
/// nothing, as when the file is being replaced.
struct Replacing {
    inner: HostLocation,
    missed: Arc<AtomicBool>,
}

struct ReplacingDirectory {
    inner: Arc<dyn Directory>,
    missed: Arc<AtomicBool>,
}

impl Location for Replacing {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        self.inner.root()
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        self.inner.directories()
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        let found = self.inner.directory(dirname, create)?;
        Ok(found.map(|inner| {
            Arc::new(ReplacingDirectory {
                inner,
                missed: Arc::clone(&self.missed),
            }) as Arc<dyn Directory>
        }))
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        self.inner.remove(dirname)
    }
}

impl Directory for ReplacingDirectory {
    fn names(&self) -> io::Result<Vec<String>> {
        self.inner.names()
    }

    fn exists(&self, name: &str) -> io::Result<bool> {
        self.inner.exists(name)
    }

    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>> {
        if name == "00000001.jpg" && !self.missed.swap(true, Ordering::SeqCst) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.inner.open(name)
    }

    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>> {
        self.inner.open_seekable(name)
    }

    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>> {
        self.inner.create(name)
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        self.inner.rename(from, to)
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        self.inner.delete(name)
    }
}

#[tokio::test]
async fn an_archive_that_misses_a_page_once_is_tried_again() {
    let missed = Arc::new(AtomicBool::new(false));
    let shared = Arc::clone(&missed);
    let rig = Rig::located(&Site::new(2), &archiving(), move |inner| {
        Arc::new(Replacing {
            inner,
            missed: shared,
        })
    })
    .await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert!(missed.load(Ordering::SeqCst));
    assert_eq!(item.state, DownloadState::Finished);
    rig.idle().await;
    assert!(rig.dir(GID).join("42.cbz").exists());
}

#[tokio::test]
async fn a_failed_archive_fails_the_download() {
    let blocked = Arc::new(Mutex::new(None::<std::path::PathBuf>));
    let mut site = Site::new(1);
    let hook = Arc::clone(&blocked);
    site.image = Arc::new(move |index, _| {
        if let Some(directory) = hook.lock().expect("hook").as_ref() {
            std::fs::create_dir_all(directory.join("ComicInfo.xml")).expect("block");
        }
        Reply::ok(image_bytes(index))
    });
    let rig = Rig::with(&site, &archiving()).await;
    *blocked.lock().expect("hook") = Some(rig.dir(GID));
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn a_missing_directory_fails_archiving() {
    let remove_at = Arc::new(Mutex::new(None::<std::path::PathBuf>));
    let mut site = Site::new(1);
    let hook = Arc::clone(&remove_at);
    site.image = Arc::new(move |index, _| {
        if let Some(directory) = hook.lock().expect("hook").take() {
            let _ = std::fs::remove_dir_all(directory);
        }
        Reply::ok(image_bytes(index))
    });
    let rig = Rig::with(&site, &archiving()).await;
    *remove_at.lock().expect("hook") = Some(rig.dir(GID));
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn a_download_exports_as_cbz_with_and_without_an_archive() {
    let rig = Rig::new(&Site::new(2)).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let location = HostLocation::new(rig.temp.path().join("download"));
    let directory = location
        .directory("42-Title", false)
        .expect("directory")
        .expect("exists");
    let engine = ehviewer_engine::Engine::new(
        ehviewer_http::Config::new("141.0.7390.122"),
        Arc::new(ehviewer_http::MemoryJar::new()),
    )
    .expect("engine");
    let context = Context {
        engine: &engine,
        site: ehviewer_net::gallery::GallerySite::Public,
        downloads: rig.library.as_ref(),
    };
    let mut subject = Gallery {
        summary: gallery(GID, 2),
        tag_groups: None,
    };
    let mut out = Vec::new();
    archive::export_as_cbz(context, &directory, &mut subject, &mut out)
        .await
        .expect("export");
    let listed: Vec<String> = entries(out).into_iter().map(|(name, _)| name).collect();
    assert_eq!(listed.len(), 3);
}
