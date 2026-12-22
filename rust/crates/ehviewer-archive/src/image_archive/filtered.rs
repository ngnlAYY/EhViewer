//! The container inside gzip and XZ streams.
//!
//! A compressed stream is only read forward, so reaching an earlier member
//! decodes it from the start again. The pass that validates the stream
//! therefore keeps what it decodes in a spool file, which members are then read
//! from at any position. The file is unlinked as soon as it is created: it
//! never outlives the archive that holds it open, however the process ends.
//! Without a spool directory, or when the stream does not fit, members are
//! decoded from the stream, forward from the last position where possible.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use super::ContainerSource;
use crate::archive_filters::DecodedSource;

/// The largest decoded stream kept in a spool file.
const MAX_SPOOL_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// The space a spool file leaves free for everything else that writes while
/// the archive is open.
const RESERVED_BYTES: u64 = 512 * 1024 * 1024;

/// A reader of a file at a position of its own, so the offset the descriptor
/// shares with its clones neither moves nor matters.
pub(super) struct Positioned {
    file: File,
    position: u64,
}

impl Positioned {
    pub(super) fn new(file: File) -> Self {
        Self { file, position: 0 }
    }
}

impl Read for Positioned {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read_at(buf, self.position)?;
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Positioned {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let target = match from {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
            SeekFrom::End(delta) => self.file.metadata()?.len().checked_add_signed(delta),
        }
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        self.position = target;
        Ok(target)
    }
}

/// The copy of a decoded stream. Running out of space or over the limit drops
/// the file, and with it the space, without failing the pass that feeds it.
pub(super) struct Spool {
    file: Option<File>,
    written: u64,
    limit: u64,
}

impl Spool {
    /// A spool in `directory`; one without a file when there is no directory or
    /// no file can be made in it.
    pub(super) fn new(directory: Option<&Path>, limit: u64) -> Self {
        Self {
            file: directory.and_then(|directory| unlinked_file(directory).ok()),
            written: 0,
            limit,
        }
    }

    /// The file holding everything written, positioned at its start.
    pub(super) fn into_file(self) -> Option<File> {
        let mut file = self.file?;
        file.rewind().ok()?;
        Some(file)
    }
}

impl Write for Spool {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(file) = &mut self.file {
            self.written = self.written.saturating_add(buf.len() as u64);
            if self.written > self.limit || file.write_all(buf).is_err() {
                self.file = None;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A new file in `directory` that no name leads to.
fn unlinked_file(directory: &Path) -> io::Result<File> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = directory.join(format!(
        "archive-spool-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}

/// The most a spool file takes where `free` bytes are free, `None` when that
/// is unknown.
pub(super) fn spool_limit(free: Option<u64>) -> u64 {
    free.map_or(0, |free| free.saturating_sub(RESERVED_BYTES))
        .min(MAX_SPOOL_BYTES)
}

fn free_bytes(directory: &Path) -> Option<u64> {
    let space = rustix::fs::statvfs(directory).ok()?;
    space.f_bavail.checked_mul(space.f_frsize)
}

/// The decoded container of `file`: spooled into `directory` when possible.
pub(super) fn open(file: &File, directory: Option<&Path>) -> io::Result<ContainerSource> {
    let limit = spool_limit(directory.and_then(free_bytes));
    let mut spool = Spool::new(directory.filter(|_| limit > 0), limit);
    let source = DecodedSource::new_copying(Positioned::new(file.try_clone()?), &mut spool)?;
    Ok(match spool.into_file() {
        Some(spooled) if source.is_filtered() => ContainerSource::Spooled(spooled),
        _ => ContainerSource::Filtered(source),
    })
}
