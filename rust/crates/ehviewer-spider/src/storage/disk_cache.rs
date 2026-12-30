//! A bounded cache of blobs in a host directory.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use ehviewer_domain::settings::read_cache_size_mib;

use super::{Blob, BlobCache};
use ehviewer_locks::Locked;

const MIB: u64 = 1024 * 1024;
const INFO_CACHE_BYTES: u64 = 20 * MIB;
const TEMP_EXTENSION: &str = "tmp";
/// How stale the modification time of an entry that is read gets before the
/// read brings it up to date; a later run orders the entries by it.
const RESTAMP_AFTER: Duration = Duration::from_mins(10);

/// The number of the process's next scratch file. Every cache draws from it,
/// so two caches over one directory never write through the same file.
static SCRATCH_NAMES: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct EntryMeta {
    file_name: String,
    tag: String,
    size: u64,
    seq: u64,
    /// The modification time of the file, as last known.
    stamped: SystemTime,
}

#[derive(Debug)]
struct CacheIndex {
    entries: HashMap<String, EntryMeta>,
    order: VecDeque<(String, u64)>,
    total_bytes: u64,
    next_seq: u64,
}

impl CacheIndex {
    fn load(directory: &PathBuf) -> io::Result<Self> {
        let mut initial: Vec<(SystemTime, String, String, String, u64)> = Vec::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let file_name = entry.file_name().to_string_lossy().into_owned();
            let Some((key_hex, tag_hex)) = file_name.split_once('.') else {
                continue;
            };
            if tag_hex == TEMP_EXTENSION {
                let _ = fs::remove_file(entry.path());
                continue;
            }
            let (Some(key), Some(tag)) = (unhex(key_hex), unhex(tag_hex)) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            initial.push((modified, key, file_name, tag, meta.len()));
        }
        initial.sort_by_key(|left| left.0);
        let mut index = Self {
            entries: HashMap::with_capacity(initial.len()),
            order: VecDeque::with_capacity(initial.len()),
            total_bytes: 0,
            next_seq: 0,
        };
        for (stamped, key, file_name, tag, size) in initial {
            if let Some(old) = index.entries.remove(&key) {
                index.total_bytes = index.total_bytes.saturating_sub(old.size);
                let _ = fs::remove_file(directory.join(old.file_name));
            }
            index.next_seq += 1;
            let seq = index.next_seq;
            index.total_bytes = index.total_bytes.saturating_add(size);
            index.order.push_back((key.clone(), seq));
            index.entries.insert(
                key,
                EntryMeta {
                    file_name,
                    tag,
                    size,
                    seq,
                    stamped,
                },
            );
        }
        Ok(index)
    }

    /// Marks the entry of `key` as the most recently used. The result tells
    /// whether its file's modification time is due to be set to `now`.
    fn touch(&mut self, key: &str, now: SystemTime) -> bool {
        let Some(meta) = self.entries.get_mut(key) else {
            return false;
        };
        self.next_seq += 1;
        meta.seq = self.next_seq;
        let due = !now
            .duration_since(meta.stamped)
            .is_ok_and(|age| age < RESTAMP_AFTER);
        if due {
            meta.stamped = now;
        }
        let seq = self.next_seq;
        self.enqueue(key.to_owned(), seq);
        due
    }

    /// Appends a recency mark and drops the superseded marks once they
    /// outnumber the entries several times over.
    fn enqueue(&mut self, key: String, seq: u64) {
        self.order.push_back((key, seq));
        if self.order.len() > self.entries.len().saturating_mul(4).saturating_add(64) {
            let entries = &self.entries;
            self.order
                .retain(|(key, seq)| entries.get(key).is_some_and(|meta| meta.seq == *seq));
        }
    }

    fn record(&mut self, key: String, file_name: String, tag: String, size: u64) {
        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.size);
        }
        self.next_seq += 1;
        let seq = self.next_seq;
        self.total_bytes = self.total_bytes.saturating_add(size);
        self.entries.insert(
            key.clone(),
            EntryMeta {
                file_name,
                tag,
                size,
                seq,
                stamped: SystemTime::now(),
            },
        );
        self.enqueue(key, seq);
    }

    fn remove_key(&mut self, key: &str) -> Option<EntryMeta> {
        let old = self.entries.remove(key)?;
        self.total_bytes = self.total_bytes.saturating_sub(old.size);
        Some(old)
    }

    fn pop_evictable(&mut self, max_bytes: u64) -> Option<EntryMeta> {
        while self.total_bytes > max_bytes {
            let (key, seq) = self.order.pop_front()?;
            if self.entries.get(&key).is_some_and(|meta| meta.seq == seq) {
                return self.remove_key(&key);
            }
        }
        None
    }
}

/// A least-recently-used blob cache in one directory.
///
/// An entry is the file `<hex key>.<hex tag>`; a write goes through a
/// uniquely named `.tmp` file, and when the entries exceed the limit the least
/// recently used are deleted until they fit. The index lock covers only index
/// updates, renames and the check that a file a read missed is gone; file
/// contents are read and written outside it, and files that leave the cache are
/// renamed to a `.tmp` name under the lock and deleted after it; opening the
/// cache deletes the `.tmp` files an earlier process left. The order of use
/// outlives the process through the files' modification times, which reads
/// update at most every ten minutes. A directory removed while the cache is
/// open is made again by the next read that misses or write.
#[derive(Debug)]
pub struct DiskCache {
    directory: PathBuf,
    max_bytes: u64,
    state: Mutex<CacheIndex>,
    /// Held through each update.
    updates: Mutex<()>,
}

impl DiskCache {
    /// A cache in `directory` (created if missing) holding at most `max_bytes`.
    ///
    /// # Errors
    /// Any failure to create or scan the directory.
    pub fn new(directory: impl Into<PathBuf>, max_bytes: u64) -> io::Result<Self> {
        let directory = directory.into();
        fs::create_dir_all(&directory)?;
        let mut index = CacheIndex::load(&directory)?;
        // The limit may be lower than the one the entries were written under.
        while let Some(evicted) = index.pop_evictable(max_bytes) {
            let _ = fs::remove_file(directory.join(evicted.file_name));
        }
        Ok(Self {
            directory,
            max_bytes,
            state: Mutex::new(index),
            updates: Mutex::new(()),
        })
    }

    /// A path in the directory that no other write or removal uses.
    fn scratch_path(&self) -> PathBuf {
        let number = SCRATCH_NAMES.fetch_add(1, Ordering::Relaxed);
        self.directory.join(format!("{number}.{TEMP_EXTENSION}"))
    }

    /// Moves the entry file `file_name` out of the entry namespace and returns
    /// where it went, or deletes it at once when it cannot be moved.
    fn retire(&self, file_name: &str) -> Option<PathBuf> {
        let from = self.directory.join(file_name);
        let to = self.scratch_path();
        if fs::rename(&from, &to).is_ok() {
            Some(to)
        } else {
            let _ = fs::remove_file(from);
            None
        }
    }

    /// The cache of pages that are being read, limited to the configured
    /// read-cache size in mebibytes, clamped to the supported range.
    ///
    /// # Errors
    /// Any failure to create or scan the directory.
    pub fn images(directory: impl Into<PathBuf>, configured_mib: i32) -> io::Result<Self> {
        let mib = u64::try_from(read_cache_size_mib(configured_mib)).unwrap_or_default();
        Self::new(directory, mib * MIB)
    }

    /// The cache of metadata files, limited to 20 MiB.
    ///
    /// # Errors
    /// Any failure to create or scan the directory.
    pub fn info(directory: impl Into<PathBuf>) -> io::Result<Self> {
        Self::new(directory, INFO_CACHE_BYTES)
    }
}

impl DiskCache {
    fn find(&self, key: &str) -> Option<(String, String)> {
        self.state
            .locked()
            .entries
            .get(key)
            .map(|meta| (meta.file_name.clone(), meta.tag.clone()))
    }

    /// Forgets the entry of `key` after a read did not find `file_name`, if
    /// that file is still missing. Between the lookup and this call the entry
    /// may leave the cache and be written again under the same name; files are
    /// renamed only under the index lock, so the look made under it agrees
    /// with the index, and no file stays behind without an entry.
    fn forget_vanished(&self, key: &str, file_name: &str) {
        let mut index = self.state.locked();
        if index
            .entries
            .get(key)
            .is_some_and(|meta| meta.file_name == file_name)
            && !self.directory.join(file_name).is_file()
        {
            index.remove_key(key);
        }
    }

    fn used(&self, key: &str, file: &File) {
        let now = SystemTime::now();
        if self.state.locked().touch(key, now) {
            // Only the order after a restart depends on it.
            let _ = file.set_modified(now);
        }
    }
}

impl BlobCache for DiskCache {
    fn tag(&self, key: &str) -> Option<String> {
        let (file_name, tag) = self.find(key)?;
        let file = File::open(self.directory.join(file_name)).ok()?;
        self.used(key, &file);
        Some(tag)
    }

    fn contains(&self, key: &str) -> bool {
        let file_name = self
            .state
            .locked()
            .entries
            .get(key)
            .map(|meta| meta.file_name.clone());
        file_name.is_some_and(|file_name| self.directory.join(file_name).is_file())
    }

    fn read(&self, key: &str) -> io::Result<Option<Blob>> {
        let Some((file_name, tag)) = self.find(key) else {
            // The system may remove the directory of a cache at any time.
            fs::create_dir_all(&self.directory)?;
            return Ok(None);
        };
        let opened = File::open(self.directory.join(&file_name)).and_then(|mut file| {
            let mut data = Vec::new();
            file.read_to_end(&mut data)?;
            Ok((file, data))
        });
        match opened {
            Ok((file, data)) => {
                self.used(key, &file);
                Ok(Some(Blob { tag, data }))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.forget_vanished(key, &file_name);
                fs::create_dir_all(&self.directory)?;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn write(&self, key: &str, tag: &str, data: &[u8]) -> io::Result<()> {
        let file_name = format!("{}.{}", hex(key), hex(tag));
        let temp = self.scratch_path();
        let written = fs::write(&temp, data).or_else(|error| {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
            fs::create_dir_all(&self.directory)?;
            fs::write(&temp, data)
        });
        if let Err(error) = written {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        let mut retired = Vec::new();
        let renamed = {
            let mut index = self.state.locked();
            let old = index.remove_key(key).map(|old| old.file_name);
            let same_name = old.as_ref() == Some(&file_name);
            if let Some(old) = old
                && !same_name
            {
                retired.extend(self.retire(&old));
            }
            let renamed = fs::rename(&temp, self.directory.join(&file_name));
            if renamed.is_ok() {
                index.record(key.to_owned(), file_name, tag.to_owned(), data.len() as u64);
                while let Some(evicted) = index.pop_evictable(self.max_bytes) {
                    retired.extend(self.retire(&evicted.file_name));
                }
            } else if same_name {
                // The entry is forgotten, so its file must not stay behind.
                retired.extend(self.retire(&file_name));
            }
            renamed
        };
        if renamed.is_err() {
            let _ = fs::remove_file(&temp);
        }
        remove_files(&retired);
        renamed
    }

    fn update(
        &self,
        key: &str,
        tag: &str,
        change: &mut dyn FnMut(Option<Blob>) -> Vec<u8>,
    ) -> io::Result<()> {
        let _turn = self.updates.locked();
        let stored = self.read(key).unwrap_or_else(|error| {
            log::warn!("cache entry unreadable: {error}");
            None
        });
        self.write(key, tag, &change(stored))
    }

    fn remove(&self, key: &str) -> bool {
        let retired = {
            let mut index = self.state.locked();
            let Some(old) = index.remove_key(key) else {
                return false;
            };
            let from = self.directory.join(old.file_name);
            let to = self.scratch_path();
            if fs::rename(&from, &to).is_err() {
                return fs::remove_file(from).is_ok();
            }
            to
        };
        fs::remove_file(retired).is_ok()
    }
}

fn remove_files(paths: &[PathBuf]) {
    for path in paths {
        let _ = fs::remove_file(path);
    }
}

fn hex(text: &str) -> String {
    ehviewer_net::hex(text.as_bytes())
}

fn unhex(text: &str) -> Option<String> {
    String::from_utf8(crate::hex::decode(text)?).ok()
}

#[cfg(test)]
mod tests;
