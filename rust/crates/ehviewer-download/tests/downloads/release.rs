//! The cleanup of loose pages that waits for a reader, while its storage is
//! slow.

use std::io::{self, Read, Write};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::{Event, HostLocation, Location};
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::{Directory, Gallery, Mode, ReadSeek};
use ehviewer_testing::site::{GID, OTHER, Site};
use ehviewer_testing::until;
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::rig::{Rig, ended, gallery};

/// Holds every deletion in one download directory while it is shut.
#[derive(Default)]
struct Latch {
    shut: Mutex<bool>,
    opened: Condvar,
    /// Told when a deletion reaches the shut latch.
    reached: Notify,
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
        self.inner.create(name)
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        self.inner.rename(from, to)
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        self.latch.pass();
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
