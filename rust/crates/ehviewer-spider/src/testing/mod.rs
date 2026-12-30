//! Shared fixtures of the unit tests.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;

use crate::storage::{Blob, BlobCache, Directory, HostDirectory, ReadSeek};
use ehviewer_locks::Locked;

pub(crate) fn summary(gid: i64, title: &str) -> GalleryItemSummary {
    GalleryItemSummary {
        title: title.to_owned(),
        tags: vec!["female:glasses".to_owned()],
        page_count: 3,
        language: Some("english".to_owned()),
        ..GalleryItemSummary::sample(gid)
    }
}

#[derive(Default)]
pub(crate) struct MemoryCache {
    entries: Mutex<HashMap<String, Blob>>,
    /// Held through each update.
    updates: Mutex<()>,
    pub(crate) fail_reads: AtomicBool,
    pub(crate) fail_writes: AtomicBool,
}

impl BlobCache for MemoryCache {
    fn contains(&self, key: &str) -> bool {
        self.entries.locked().contains_key(key)
    }

    fn read(&self, key: &str) -> io::Result<Option<Blob>> {
        if self.fail_reads.load(Ordering::SeqCst) {
            return Err(io::Error::other("read failed"));
        }
        Ok(self.entries.locked().get(key).cloned())
    }

    fn write(&self, key: &str, tag: &str, data: &[u8]) -> io::Result<()> {
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err(io::Error::other("write failed"));
        }
        self.entries.locked().insert(
            key.to_owned(),
            Blob {
                tag: tag.to_owned(),
                data: data.to_vec(),
            },
        );
        Ok(())
    }

    fn update(
        &self,
        key: &str,
        tag: &str,
        change: &mut dyn FnMut(Option<Blob>) -> Vec<u8>,
    ) -> io::Result<()> {
        let _turn = self.updates.locked();
        let stored = self.read(key).ok().flatten();
        self.write(key, tag, &change(stored))
    }

    fn remove(&self, key: &str) -> bool {
        self.entries.locked().remove(key).is_some()
    }
}

/// A host directory whose operations fail on demand.
pub(crate) struct Flaky {
    pub(crate) inner: HostDirectory,
    pub(crate) fail_names: AtomicBool,
    pub(crate) fail_create: AtomicBool,
    pub(crate) fail_delete: AtomicBool,
    pub(crate) fail_rename: AtomicBool,
    pub(crate) fail_open: AtomicBool,
    /// Makes a writer store one byte and then fail, as a full disk does.
    pub(crate) fail_write: AtomicBool,
    /// Holds the next delete once the file is gone: it reports on the sender
    /// and returns when the receiver does.
    pub(crate) hold_delete: Mutex<Option<(Sender<()>, Receiver<()>)>>,
}

impl Flaky {
    pub(crate) fn new(path: &std::path::Path) -> Arc<Self> {
        Arc::new(Self {
            inner: HostDirectory::new(path),
            fail_names: AtomicBool::new(false),
            fail_create: AtomicBool::new(false),
            fail_delete: AtomicBool::new(false),
            fail_rename: AtomicBool::new(false),
            fail_open: AtomicBool::new(false),
            fail_write: AtomicBool::new(false),
            hold_delete: Mutex::new(None),
        })
    }
}

/// A writer on a full disk.
struct Full;

impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn fails(flag: &AtomicBool) -> io::Result<()> {
    if flag.load(Ordering::SeqCst) {
        Err(io::Error::other("injected failure"))
    } else {
        Ok(())
    }
}

impl Directory for Flaky {
    fn names(&self) -> io::Result<Vec<String>> {
        fails(&self.fail_names)?;
        self.inner.names()
    }

    fn exists(&self, name: &str) -> io::Result<bool> {
        self.inner.exists(name)
    }

    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>> {
        fails(&self.fail_open)?;
        self.inner.open(name)
    }

    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>> {
        fails(&self.fail_open)?;
        self.inner.open_seekable(name)
    }

    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>> {
        fails(&self.fail_create)?;
        let mut writer = self.inner.create(name)?;
        if self.fail_write.load(Ordering::SeqCst) {
            writer.write_all(b"c")?;
            return Ok(Box::new(Full));
        }
        Ok(writer)
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        fails(&self.fail_rename)?;
        self.inner.rename(from, to)
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        fails(&self.fail_delete)?;
        let deleted = self.inner.delete(name);
        let hold = self.hold_delete.locked().take();
        if let Some((gone, resume)) = hold {
            let _ = gone.send(());
            let _ = resume.recv();
        }
        deleted
    }
}
