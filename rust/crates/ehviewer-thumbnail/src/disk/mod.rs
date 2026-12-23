//! The disk cache of fetched bytes.
//!
//! An entry is stored in the host's blob cache under the SHA-1 of the cache
//! key, which keeps the file name short whatever the key is. The tag of the
//! blob is the HTTP status of the response: a 2xx response stores its body, and
//! the statuses of `CACHEABLE_FAILURES` store the failure itself.

use std::io;
use std::sync::Arc;

use ehviewer_spider::BlobCache;
use sha1::{Digest, Sha1};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Stored {
    /// The body of a 2xx response.
    Image(Vec<u8>),
    Failure(u16),
}

/// The statuses outside 2xx that are cacheable by default.
const CACHEABLE_FAILURES: [u16; 7] = [300, 301, 404, 405, 410, 414, 501];

pub(crate) fn is_cacheable(status: u16) -> bool {
    (200..300).contains(&status) || CACHEABLE_FAILURES.contains(&status)
}

#[derive(Clone)]
pub(crate) struct Disk {
    cache: Arc<dyn BlobCache>,
}

impl Disk {
    pub(crate) fn new(cache: Arc<dyn BlobCache>) -> Self {
        Self { cache }
    }

    pub(crate) fn contains(&self, key: &str) -> bool {
        self.cache.contains(&name(key))
    }

    /// The entry of `key`; an entry whose tag is not a status is no entry.
    pub(crate) fn read(&self, key: &str) -> io::Result<Option<Stored>> {
        let Some(blob) = self.cache.read(&name(key))? else {
            return Ok(None);
        };
        Ok(blob.tag.parse::<u16>().ok().map(|status| {
            if (200..300).contains(&status) {
                Stored::Image(blob.data)
            } else {
                Stored::Failure(status)
            }
        }))
    }

    pub(crate) fn write(&self, key: &str, status: u16, data: &[u8]) -> io::Result<()> {
        self.cache.write(&name(key), &status.to_string(), data)
    }
}

fn name(key: &str) -> String {
    ehviewer_net::hex(&Sha1::digest(key.as_bytes()))
}

#[cfg(test)]
mod tests;
