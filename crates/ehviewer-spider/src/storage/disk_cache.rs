//! A bounded cache of blobs in a host directory.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use ehviewer_domain::settings::read_cache_size_mib;

use super::{Blob, BlobCache};
use crate::locks::Locked;

const MIB: u64 = 1024 * 1024;
/// The size limit of the cache of metadata files.
const INFO_CACHE_BYTES: u64 = 20 * MIB;
/// The configured read-cache size in mebibytes when none is set.
pub const DEFAULT_READ_CACHE_MIB: i32 = 640;
const TEMP_EXTENSION: &str = "tmp";

/// A least-recently-used blob cache in one directory.
///
/// An entry is the file `<hex key>.<hex tag>`; a write goes through a
/// `.tmp` file, and when the entries exceed the limit the least recently used
/// are deleted until they fit.
#[derive(Debug)]
pub struct DiskCache {
    directory: PathBuf,
    max_bytes: u64,
    guard: Mutex<()>,
}

impl DiskCache {
    /// A cache in `directory` (created if missing) holding at most `max_bytes`.
    ///
    /// # Errors
    /// Any failure to create the directory.
    pub fn new(directory: impl Into<PathBuf>, max_bytes: u64) -> io::Result<Self> {
        let directory = directory.into();
        fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
            max_bytes,
            guard: Mutex::new(()),
        })
    }

    /// The cache of pages that are being read, limited to the configured
    /// read-cache size in mebibytes, clamped to the supported range.
    ///
    /// # Errors
    /// Any failure to create the directory.
    pub fn images(directory: impl Into<PathBuf>, configured_mib: i32) -> io::Result<Self> {
        let mib = u64::try_from(read_cache_size_mib(configured_mib)).unwrap_or_default();
        Self::new(directory, mib * MIB)
    }

    /// The cache of metadata files, limited to 20 MiB.
    ///
    /// # Errors
    /// Any failure to create the directory.
    pub fn info(directory: impl Into<PathBuf>) -> io::Result<Self> {
        Self::new(directory, INFO_CACHE_BYTES)
    }

    fn entries(&self, key: &str) -> io::Result<Vec<(PathBuf, String)>> {
        let prefix = format!("{}.", hex(key));
        let mut found = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if let Some(tag) = name.strip_prefix(&prefix)
                && tag != TEMP_EXTENSION
                && let Some(tag) = unhex(tag)
            {
                found.push((self.directory.join(&name), tag));
            }
        }
        Ok(found)
    }

    fn evict(&self) -> io::Result<()> {
        let mut files = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            files.push((
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                meta.len(),
                entry.path(),
            ));
        }
        files.sort();
        let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
        for (_, size, path) in files {
            if total <= self.max_bytes {
                break;
            }
            fs::remove_file(path)?;
            total -= size;
        }
        Ok(())
    }
}

impl BlobCache for DiskCache {
    fn contains(&self, key: &str) -> bool {
        let _guard = self.guard.locked();
        self.entries(key).is_ok_and(|entries| !entries.is_empty())
    }

    fn read(&self, key: &str) -> io::Result<Option<Blob>> {
        let _guard = self.guard.locked();
        let Some((path, tag)) = self.entries(key)?.into_iter().next() else {
            return Ok(None);
        };
        let data = fs::read(&path)?;
        touch(&path)?;
        Ok(Some(Blob { tag, data }))
    }

    fn write(&self, key: &str, tag: &str, data: &[u8]) -> io::Result<()> {
        let _guard = self.guard.locked();
        for (path, _) in self.entries(key)? {
            fs::remove_file(path)?;
        }
        let base = hex(key);
        let temp = self.directory.join(format!("{base}.{TEMP_EXTENSION}"));
        fs::write(&temp, data)?;
        fs::rename(&temp, self.directory.join(format!("{base}.{}", hex(tag))))?;
        self.evict()
    }

    fn remove(&self, key: &str) -> bool {
        let _guard = self.guard.locked();
        let Ok(entries) = self.entries(key) else {
            return false;
        };
        let mut removed = false;
        for (path, _) in entries {
            removed |= fs::remove_file(path).is_ok();
        }
        removed
    }
}

/// Marks a file as used now.
fn touch(path: &Path) -> io::Result<()> {
    let file: File = OpenOptions::new().write(true).open(path)?;
    file.set_modified(SystemTime::now())
}

fn hex(text: &str) -> String {
    crate::hex::encode(text.as_bytes())
}

fn unhex(text: &str) -> Option<String> {
    String::from_utf8(crate::hex::decode(text)?).ok()
}

#[cfg(test)]
mod tests;
