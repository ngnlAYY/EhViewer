//! The cleanup of loose pages: while its storage or the archive writer is slow,
//! and what it does when a reader holds the gallery.

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::{Event, HostLocation, Location};
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::{Directory, Gallery, Mode, Queen, ReadSeek};
use ehviewer_testing::site::{GID, OTHER, Site, image_bytes};
use ehviewer_testing::{Reply, until};
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::rig::{Rig, ended, gallery};

/// Holds every deletion in one download directory, and the start of its
/// archive, while it is shut.
#[derive(Default)]
struct Latch {
    shut: Mutex<bool>,
    opened: Condvar,
    /// Told when a call reaches the shut latch.
    reached: Notify,
    /// Deletions pass the shut latch, which then holds the archive only.
    spares_deletions: AtomicBool,
}

impl Latch {
    fn set(&self, shut: bool) {
        *self.shut.lock().expect("latch") = shut;
        self.opened.notify_all();
    }

    fn pass(&self) {
        let mut shut = self.shut.lock().expect("latch");
        if *shut {
            self.reached.notify_one();
        }
        while *shut {
            shut = self.opened.wait(shut).expect("latch");
        }
    }
}

/// Opens the latch when a test ends, also a failing one, so that the runtime
/// can join the held thread.
struct OpenOnDrop(Arc<Latch>);

impl Drop for OpenOnDrop {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

struct SlowLocation {
    inner: HostLocation,
    dirname: String,
    latch: Arc<Latch>,
}

impl Location for SlowLocation {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        self.inner.root()
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        self.inner.directories()
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        let directory = self.inner.directory(dirname, create)?;
        if dirname != self.dirname {
            return Ok(directory);
        }
        Ok(directory.map(|inner| {
            Arc::new(SlowDirectory {
                inner,
                latch: Arc::clone(&self.latch),
            }) as Arc<dyn Directory>
        }))
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        if dirname == self.dirname {
            self.latch.pass();
        }
        self.inner.remove(dirname)
    }
}

struct SlowDirectory {
    inner: Arc<dyn Directory>,
    latch: Arc<Latch>,
}

impl Directory for SlowDirectory {
    fn names(&self) -> io::Result<Vec<String>> {
        self.inner.names()
    }

    fn exists(&self, name: &str) -> io::Result<bool> {
        self.inner.exists(name)
    }

    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>> {
        self.inner.open(name)
    }

    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>> {
        self.inner.open_seekable(name)
    }

    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>> {
        if name.ends_with(".cbz.tmp") {
            self.latch.pass();
        }
        self.inner.create(name)
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        self.inner.rename(from, to)
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        if !self.latch.spares_deletions.load(Ordering::SeqCst) {
            self.latch.pass();
        }
        self.inner.delete(name)
    }
}

/// Fails a test whose step would otherwise hang.
async fn prompt<T>(step: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(10), step)
        .await
        .expect("not held back by the cleanup")
}

/// A rig whose download of `GID` is archived and shared with a reader, and
/// whose cleanup, once the reader lets go, is held at its first deletion.
async fn held_cleanup() -> (Rig, UnboundedReceiver<Event>, OpenOnDrop) {
    let latch = Arc::new(Latch::default());
    let slow = Arc::clone(&latch);
    let rig = Rig::located(
        &Site::new(2),
        &[("save_as_cbz", Value::Boolean(true))],
        move |inner| {
            Arc::new(SlowLocation {
                inner,
                dirname: format!("{GID}-Title"),
                latch: slow,
            })
        },
    )
    .await;
    let read = reader(&rig);
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let open = OpenOnDrop(Arc::clone(&latch));
    latch.set(true);
    rig.registry
        .release(&read, Mode::Read, false)
        .await
        .expect("release");
    prompt(latch.reached.notified()).await;
    (rig, events, open)
}

#[tokio::test]
async fn a_slow_cleanup_holds_back_no_other_gallery() {
    let (rig, mut events, open) = held_cleanup().await;
    assert!(rig.manager.is_stopping());
    prompt(rig.manager.start_download(&gallery(OTHER, 2), None))
        .await
        .expect("other");
    let other = prompt(ended(&mut events, OTHER)).await;
    assert_eq!(other.state, DownloadState::Finished);

    // The held gallery itself waits for its cleanup.
    prompt(rig.manager.start_download(&gallery(GID, 2), None))
        .await
        .expect("again");
    assert_eq!(rig.library.state(GID), DownloadState::Downloading);
    open.0.set(false);
    let again = prompt(ended(&mut events, GID)).await;
    assert_eq!(again.state, DownloadState::Finished);
    rig.idle().await;
    assert!(!rig.dir(GID).join("00000001.jpg").exists());
    assert!(rig.dir(GID).join("42.cbz").exists());
}

#[tokio::test]
async fn the_end_of_a_cleanup_is_reported() {
    let (rig, mut events, open) = held_cleanup().await;
    while events.try_recv().is_ok() {}
    open.0.set(false);
    prompt(until(&mut events, |event| {
        matches!(event, Event::Changed(item) if item.gid() == GID && !rig.manager.is_stopping())
            .then_some(())
    }))
    .await;
    assert!(!rig.dir(GID).join(".ehviewer").exists());
}

/// A site of `pages` pages whose images of gallery `stalled` never arrive.
fn stalled(pages: usize, stalled: i64) -> Site {
    let mut site = Site::new(pages);
    site.image = Arc::new(move |index, request| {
        if request.path().contains(&format!("/img/{stalled}/")) {
            Reply::ok(image_bytes(index)).stalling_after(0)
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    site
}

/// A reader of the two-page gallery `GID`, which the downloads share.
fn reader(rig: &Rig) -> Arc<Queen> {
    rig.registry
        .obtain(
            Gallery {
                summary: gallery(GID, 2),
                tag_groups: None,
            },
            Mode::Read,
        )
        .expect("read")
}

async fn cleaned(rig: &Rig) {
    prompt(async {
        while rig.dir(GID).join("00000001.jpg").exists() || rig.manager.is_stopping() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}

/// A rig whose download of `GID` is archived, and whose cleanup waits for the
/// returned reader.
async fn waiting_cleanup(site: &Site) -> (Rig, UnboundedReceiver<Event>, Arc<Queen>) {
    let rig = Rig::with(site, &[("save_as_cbz", Value::Boolean(true))]).await;
    let read = reader(&rig);
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    assert!(rig.dir(GID).join("00000001.jpg").exists());
    (rig, events, read)
}

#[tokio::test]
async fn a_stop_waits_for_the_archive_writer_and_then_removes_the_pages() {
    let latch = Arc::new(Latch::default());
    let slow = Arc::clone(&latch);
    let rig = Rig::located(
        &Site::new(2),
        &[("save_as_cbz", Value::Boolean(true))],
        move |inner| {
            Arc::new(SlowLocation {
                inner,
                dirname: format!("{GID}-Title"),
                latch: slow,
            })
        },
    )
    .await;
    let open = OpenOnDrop(Arc::clone(&latch));
    latch.spares_deletions.store(true, Ordering::SeqCst);
    latch.set(true);
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    prompt(latch.reached.notified()).await;
    prompt(rig.manager.stop_download(GID)).await.expect("stop");
    assert!(rig.manager.is_stopping());
    open.0.set(false);
    rig.idle().await;
    assert!(rig.dir(GID).join("42.cbz").exists());
    assert!(!rig.dir(GID).join("00000001.jpg").exists());
}

#[tokio::test]
async fn a_start_of_an_archived_gallery_leaves_a_reader_its_pages() {
    let (rig, mut events, read) = waiting_cleanup(&Site::new(2)).await;
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("again");
    prompt(ended(&mut events, GID)).await;
    rig.idle().await;
    assert!(rig.dir(GID).join("00000001.jpg").exists());
    rig.registry
        .release(&read, Mode::Read, false)
        .await
        .expect("release");
    cleaned(&rig).await;
    assert!(rig.dir(GID).join("42.cbz").exists());
}

#[tokio::test]
async fn a_running_download_of_another_gallery_holds_back_no_cleanup() {
    let (rig, _events, read) = waiting_cleanup(&stalled(2, OTHER)).await;
    rig.manager
        .start_download(&gallery(OTHER, 2), None)
        .await
        .expect("other");
    rig.registry
        .release(&read, Mode::Read, false)
        .await
        .expect("release");
    cleaned(&rig).await;
    assert_eq!(rig.library.state(OTHER), DownloadState::Downloading);
    assert!(rig.dir(GID).join("42.cbz").exists());
    rig.manager.stop_all().await.expect("stop");
}

#[tokio::test]
async fn the_cleanup_of_a_removed_download_announces_nothing() {
    let (rig, mut events, read) = waiting_cleanup(&Site::new(2)).await;
    rig.manager
        .delete_download(GID, false)
        .await
        .expect("delete");
    while events.try_recv().is_ok() {}
    rig.registry
        .release(&read, Mode::Read, false)
        .await
        .expect("release");
    cleaned(&rig).await;
    assert!(rig.dir(GID).join("42.cbz").exists());
    assert!(events.try_recv().is_err(), "no event of a removed download");
}

fn two_page_archive() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    for (index, name) in ["00000001.jpg", "00000002.jpg"].into_iter().enumerate() {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("member");
        zip.write_all(&image_bytes(index)).expect("page");
    }
    zip.finish().expect("archive").into_inner()
}

/// A site that never lists the pages of `GID`, so that its download runs on
/// and knows no page count but the one it was started with.
fn unlisted() -> Site {
    let mut site = Site::new(2);
    let viewer = Arc::clone(&site.viewer);
    site.viewer = Arc::new(move |request| {
        if request.path().starts_with(&format!("/mpv/{GID}/")) {
            Reply::ok("").stalling_after(0)
        } else {
            viewer(request)
        }
    });
    let previews = Arc::clone(&site.previews);
    site.previews = Arc::new(move |page, request| {
        if request.path().starts_with(&format!("/g/{GID}/")) {
            Reply::ok("").stalling_after(0)
        } else {
            previews(page, request)
        }
    });
    site
}

/// A reader lets go of a stopped download while the download of an update of
/// the same gallery is about to take the directory: the pages that the update
/// takes out of the old archive are not the old cleanup's to remove.
#[tokio::test]
async fn a_cleanup_is_left_to_a_run_that_holds_the_gallery_again() {
    let latch = Arc::new(Latch::default());
    let slow = Arc::clone(&latch);
    let rig = Rig::located(
        &unlisted(),
        &[("save_as_cbz", Value::Boolean(true))],
        move |inner| {
            Arc::new(SlowLocation {
                inner,
                dirname: format!("{OTHER}-Title"),
                latch: slow,
            })
        },
    )
    .await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(OTHER, 2), None)
        .await
        .expect("other");
    prompt(ended(&mut events, OTHER)).await;
    let read = reader(&rig);
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    rig.manager.stop_download(GID).await.expect("stop");
    rig.idle().await;
    std::fs::create_dir_all(rig.dir(GID)).expect("directory");
    std::fs::write(rig.dir(GID).join("42.cbz"), two_page_archive()).expect("archive");

    // A removal holds up the commands, so that the update is queued before the
    // cleanup that the reader's release wakes.
    let open = OpenOnDrop(Arc::clone(&latch));
    latch.set(true);
    let manager = Arc::clone(&rig.manager);
    let removal = tokio::spawn(async move { manager.delete_download(OTHER, true).await });
    prompt(latch.reached.notified()).await;
    let manager = Arc::clone(&rig.manager);
    let update = tokio::spawn(async move { manager.start_download(&gallery(GID, 3), None).await });
    tokio::task::yield_now().await;
    rig.registry
        .release(&read, Mode::Read, false)
        .await
        .expect("release");
    prompt(read.stopped()).await;
    tokio::task::yield_now().await;
    open.0.set(false);
    prompt(removal).await.expect("joined").expect("removal");
    prompt(update).await.expect("joined").expect("update");

    // Commands take their turn in order: once this one ran, so did the cleanup.
    prompt(rig.manager.stop_range(&[])).await.expect("turn");
    prompt(async {
        while rig.manager.is_stopping() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert_eq!(rig.library.state(GID), DownloadState::Downloading);
    assert!(rig.dir(GID).join("00000001.jpg").exists());
    assert!(rig.dir(GID).join("00000002.jpg").exists());
    rig.manager.stop_all().await.expect("stop all");
}
