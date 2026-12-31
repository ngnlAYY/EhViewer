//! The images of a solid 7z or RAR stream, decompressed once.
//!
//! A member of such a stream decodes only after every member before it, so
//! reading one page at a time decompresses the stream again for each. A thread
//! of the open archive decodes it forward once and copies each image into one
//! unlinked file, from which the image is read as often as asked, without the
//! archive and without waiting for the decoder once it is there. An image the
//! thread cannot keep is extracted from the archive, which reports why.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use ehviewer_locks::Locked;

use super::copy::copy_exact;
use super::filtered::{self, Positioned};
use super::{ImageArchiveError, ImageEntry};

#[cfg(test)]
mod tests;

type Watcher = Arc<dyn Fn(usize) + Send + Sync>;

/// Where the bytes of an image are.
#[derive(Clone, Copy)]
enum Place {
    /// In the archive alone.
    Elsewhere,
    /// The decoder has yet to reach the image.
    Pending { size: u64 },
    /// In the spool file.
    Kept { offset: u64, size: u64 },
}

struct State {
    /// One place for each image.
    places: Vec<Place>,
    /// The images of each part of the archive that decodes on its own.
    groups: Vec<Vec<usize>>,
    started: Vec<bool>,
    /// The group asked for last, decoded next unless it has been.
    wanted: usize,
    /// The bytes of the spool file that are given out.
    end: u64,
    watcher: Option<Watcher>,
}

struct Shared {
    spool: File,
    state: Mutex<State>,
    settled: Condvar,
    stopped: Arc<AtomicBool>,
}

impl Shared {
    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    fn take_group(&self) -> Option<usize> {
        if self.stopped() {
            return None;
        }
        let mut state = self.state.locked();
        let group = (state.wanted..state.groups.len())
            .chain(0..state.wanted)
            .find(|&group| !state.started[group])?;
        state.started[group] = true;
        Some(group)
    }

    /// Gives up the images of `group`, or of every group, that are still
    /// pending.
    fn abandon(&self, group: Option<usize>) {
        let (abandoned, watcher) = {
            let mut state = self.state.locked();
            let mut slots = match group {
                Some(group) => state.groups[group].clone(),
                None => (0..state.places.len()).collect(),
            };
            slots.retain(|&slot| matches!(state.places[slot], Place::Pending { .. }));
            for &slot in &slots {
                state.places[slot] = Place::Elsewhere;
            }
            (slots, state.watcher.clone())
        };
        self.settled.notify_all();
        // Called without the lock, so the watcher may ask about any image.
        if let Some(watcher) = watcher {
            for slot in abandoned {
                watcher(slot);
            }
        }
    }
}

/// The images the decoder of a solid archive keeps. A clone reads them without
/// the archive.
#[derive(Clone)]
pub struct KeptImages {
    shared: Arc<Shared>,
}

impl KeptImages {
    /// Whether the decoder has yet to reach image `index`, so reading it waits.
    #[must_use]
    pub fn is_pending(&self, index: usize) -> bool {
        matches!(
            self.shared.state.locked().places.get(index),
            Some(Place::Pending { .. })
        )
    }

    /// Calls `watcher`, on the decoder's thread, with each image that stops
    /// being pending from now on, until the decoder is stopped.
    pub fn watch(&self, watcher: impl Fn(usize) + Send + Sync + 'static) {
        self.shared.state.locked().watcher = Some(Arc::new(watcher));
    }

    /// Image `index` is needed: the part of the archive holding it is decoded
    /// as soon as the one being decoded ends.
    pub fn want(&self, index: usize) {
        let mut state = self.shared.state.locked();
        if let Some(group) = state.groups.iter().position(|group| group.contains(&index)) {
            state.wanted = group;
        }
    }

    /// Writes image `index` to `output`, waiting while it is pending; `None`,
    /// with nothing written, when it is not kept and the archive has to extract
    /// it.
    pub fn write_to(
        &self,
        index: usize,
        output: &mut dyn Write,
    ) -> Option<Result<u64, ImageArchiveError>> {
        // A kept image says nothing about what the decoder should do next.
        if self.is_pending(index) {
            self.want(index);
        }
        let place = {
            let state = self
                .shared
                .settled
                .wait_while(self.shared.state.locked(), |state| {
                    matches!(state.places.get(index), Some(Place::Pending { .. }))
                })
                .unwrap_or_else(PoisonError::into_inner);
            state.places.get(index).copied()
        };
        match place {
            Some(Place::Kept { offset, size }) => Some(self.read(offset, size, output)),
            _ => None,
        }
    }

    /// Ends the decoding without waiting for the thread, which stops at its
    /// next write, a RAR decoder also inside a member. The images kept so far
    /// stay readable.
    pub fn stop(&self) {
        self.shared.stopped.store(true, Ordering::SeqCst);
        self.shared.state.locked().watcher = None;
        self.shared.abandon(None);
    }

    fn read(
        &self,
        offset: u64,
        size: u64,
        output: &mut dyn Write,
    ) -> Result<u64, ImageArchiveError> {
        let mut spool = Positioned::new(self.shared.spool.try_clone()?);
        spool.seek(SeekFrom::Start(offset))?;
        copy_exact(&mut spool.take(size), output, size)
    }
}

/// The open archive's hold on its decoder, which stops when this is dropped.
pub(super) struct Keeper(KeptImages);

impl Keeper {
    pub(super) fn images(&self) -> &KeptImages {
        &self.0
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// The place in the spool file of a member being decoded.
#[derive(Clone)]
pub(super) struct Ticket {
    slot: usize,
    offset: u64,
    size: u64,
    written: Arc<AtomicU64>,
}

/// What the decoder writes a member to. Every write fails once the decoder is
/// stopped, which is how a codec is made to return.
pub(super) struct MemberWriter {
    shared: Arc<Shared>,
    /// `None` for a member that is decoded and dropped.
    ticket: Option<Ticket>,
}

impl Write for MemberWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.shared.stopped() {
            return Err(io::Error::other("the archive is closed"));
        }
        if let Some(ticket) = &self.ticket {
            let at = ticket.written.load(Ordering::Relaxed);
            let end = at.saturating_add(buf.len() as u64);
            if end > ticket.size {
                return Err(io::Error::other("a member exceeds its declared size"));
            }
            self.shared.spool.write_all_at(buf, ticket.offset + at)?;
            ticket.written.store(end, Ordering::Relaxed);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The decoding thread's end of the spool.
pub(super) struct Decoding {
    shared: Arc<Shared>,
}

impl Decoding {
    /// Set once the decoding is to stop, for a codec that watches a flag.
    pub(super) fn stop_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.shared.stopped)
    }

    /// The writer of the next member, which is image `slot` or no image, and
    /// the ticket to [keep](Self::keep) the image with.
    pub(super) fn member(&self, slot: Option<usize>) -> (MemberWriter, Option<Ticket>) {
        let ticket = slot.and_then(|slot| {
            let mut state = self.shared.state.locked();
            let Some(&Place::Pending { size }) = state.places.get(slot) else {
                return None;
            };
            let offset = state.end;
            state.end = offset.saturating_add(size);
            Some(Ticket {
                slot,
                offset,
                size,
                written: Arc::default(),
            })
        });
        let writer = MemberWriter {
            shared: Arc::clone(&self.shared),
            ticket: ticket.clone(),
        };
        (writer, ticket)
    }

    /// Publishes a member that decoded and passed its checks, when all of it is
    /// in the spool file.
    pub(super) fn keep(&self, ticket: &Ticket) {
        if ticket.written.load(Ordering::Relaxed) != ticket.size {
            return;
        }
        let watcher = {
            let mut state = self.shared.state.locked();
            if !matches!(state.places[ticket.slot], Place::Pending { .. }) {
                return;
            }
            state.places[ticket.slot] = Place::Kept {
                offset: ticket.offset,
                size: ticket.size,
            };
            state.watcher.clone()
        };
        self.shared.settled.notify_all();
        if let Some(watcher) = watcher {
            watcher(ticket.slot);
        }
    }
}

/// Starts a thread that calls `decode` for each of `groups`, the images of
/// `entries` that decode together. `None`, and the images are extracted from
/// the archive, without a directory, without a group, when the images do not
/// fit the free space of the directory or when no file or thread can be made.
pub(super) fn start(
    directory: Option<&Path>,
    entries: &[ImageEntry],
    groups: Vec<Vec<usize>>,
    decode: impl FnMut(usize, &Decoding) + Send + 'static,
) -> Option<Keeper> {
    let directory = directory?;
    if groups.is_empty() {
        return None;
    }
    let mut places = vec![Place::Elsewhere; entries.len()];
    let mut total = 0_u64;
    for &slot in groups.iter().flatten() {
        let size = entries.get(slot)?.size;
        places[slot] = Place::Pending { size };
        total = total.saturating_add(size);
    }
    if total > filtered::spool_limit(filtered::free_bytes(directory)) {
        return None;
    }
    let shared = Arc::new(Shared {
        spool: tempfile::tempfile_in(directory).ok()?,
        state: Mutex::new(State {
            places,
            started: vec![false; groups.len()],
            groups,
            wanted: 0,
            end: 0,
            watcher: None,
        }),
        settled: Condvar::new(),
        stopped: Arc::default(),
    });
    let decoding = Decoding {
        shared: Arc::clone(&shared),
    };
    thread::Builder::new()
        .name("solid-decoder".to_owned())
        .spawn(move || run(&decoding, decode))
        .ok()?;
    Some(Keeper(KeptImages { shared }))
}

/// Gives up what is pending when the thread ends, also by a panic, so nothing
/// waits for it.
struct Ending<'a>(&'a Shared);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.0.abandon(None);
    }
}

fn run(decoding: &Decoding, mut decode: impl FnMut(usize, &Decoding)) {
    let _ending = Ending(&decoding.shared);
    while let Some(group) = decoding.shared.take_group() {
        decode(group, decoding);
        decoding.shared.abandon(Some(group));
    }
}
