//! The steps every route ends in: the memory cache, the bytes, decoding and
//! the memory cache again.

use std::sync::Arc;

use ehviewer_reader::decode::decode_with;
use ehviewer_reader::picture::{Image, Residency};
use ehviewer_spider::Directory;

use super::decode::{entry_size, options, pixel_format};
use super::{Loaded, Origin, PixelFormat, Shared, blocking};
use crate::disk::{Stored, is_cacheable};
use crate::downloaded::OLD_NAME;
use crate::error::Error;
use crate::fetch;
use crate::memory::Entry;
use crate::request::{Decode, Request};

/// Where the bytes of a request come from.
pub(super) enum Source {
    /// The disk cache, then the network.
    Remote,
    /// A file of a download directory.
    File {
        directory: Arc<dyn Directory>,
        name: String,
    },
}

/// Bytes with where they came from and the disk key they are stored under.
struct Bytes {
    data: Arc<Vec<u8>>,
    origin: Origin,
    disk_key: Option<String>,
}

impl Shared {
    pub(super) fn cached_memory(&self, request: &Request, key: &str) -> Option<Loaded> {
        if !request.memory_policy.read {
            return None;
        }
        let entry = self.memory.get(key)?;
        if !request.allow_hardware && entry.residency == Residency::Hardware {
            return None;
        }
        Some(loaded(
            request,
            &entry,
            Origin::MemoryCache,
            Some(key.to_owned()),
        ))
    }

    /// Loads `request` from `source`. A request that only warms the disk cache
    /// ends at once when the disk cache holds its entry.
    pub(super) async fn produce(&self, request: &Request, source: Source) -> Result<Loaded, Error> {
        if request.decode == Decode::Discard
            && matches!(source, Source::Remote)
            && let Some(key) = request.disk_read_key()
        {
            let (disk, probe) = (self.disk.clone(), key.to_owned());
            if blocking(move || disk.contains(&probe)).await? {
                return Ok(warmed(request, Origin::Disk, Some(key.to_owned())));
            }
        }
        self.load_from(request, source, false)
            .await
            .map(|(loaded, _)| loaded)
    }

    /// Loads `request` from `source`, also returning the fetched or read bytes
    /// when they were stored in the disk cache.
    pub(super) async fn produce_with_bytes(
        &self,
        request: &Request,
        source: Source,
    ) -> Result<(Loaded, Option<Arc<Vec<u8>>>), Error> {
        self.load_from(request, source, true).await
    }

    /// The steps of a load; `keep_bytes` keeps the encoded bytes alive beyond
    /// the decode for the caller.
    async fn load_from(
        &self,
        request: &Request,
        source: Source,
        keep_bytes: bool,
    ) -> Result<(Loaded, Option<Arc<Vec<u8>>>), Error> {
        let key = request.memory_cache_key();
        if let Some(key) = key
            && let Some(hit) = self.cached_memory(request, key)
        {
            return Ok((hit, None));
        }
        let is_remote = matches!(source, Source::Remote);
        let bytes = match source {
            Source::Remote => self.remote(request).await?,
            Source::File { directory, name } => {
                let data = blocking(move || directory.read_file(&name))
                    .await?
                    .map_err(Error::Storage)?;
                Bytes {
                    data: Arc::new(data),
                    origin: Origin::Disk,
                    disk_key: None,
                }
            }
        };
        if request.decode == Decode::Discard {
            let retained =
                (keep_bytes && bytes.disk_key.is_some()).then(|| Arc::clone(&bytes.data));
            return Ok((warmed(request, bytes.origin, bytes.disk_key), retained));
        }
        let retained =
            (keep_bytes && is_remote && bytes.disk_key.is_some()).then(|| Arc::clone(&bytes.data));
        let entry = self.decode(request, bytes.data, bytes.disk_key).await?;
        let stored = match key {
            Some(key) if request.memory_policy.write => {
                self.memory.set(key, Arc::clone(&entry));
                Some(key.to_owned())
            }
            _ => None,
        };
        Ok((loaded(request, &entry, bytes.origin, stored), retained))
    }

    /// The bytes of the request's URL: the disk cache when it reads, else the
    /// network, whose cacheable answers the disk cache stores when it writes.
    ///
    /// A request without a memory key that reads the disk cache has the turn of
    /// its disk key from the read to the write, so the requests of one entry
    /// that come during a fetch find its answer in the disk cache. A request
    /// that waited for its turn and finds no entry gives the turn back before
    /// it fetches: the requests behind it fetch at the same time.
    async fn remote(&self, request: &Request) -> Result<Bytes, Error> {
        let key = request.disk_cache_key().to_owned();
        let turn = match (request.memory_cache_key(), request.disk_read_key()) {
            (None, Some(key)) => Some(self.flights.enter(key).await),
            _ => None,
        };
        if request.disk_policy.read {
            let (disk, read) = (self.disk.clone(), key.clone());
            match blocking(move || disk.read(&read))
                .await?
                .map_err(Error::Storage)?
            {
                Some(Stored::Image(data)) => {
                    return Ok(Bytes {
                        data: Arc::new(data),
                        origin: Origin::Disk,
                        disk_key: Some(key),
                    });
                }
                Some(Stored::Failure(status)) => return Err(Error::Status(status)),
                None => {}
            }
        }
        let _turn = turn.filter(|turn| !turn.waited());
        let fetched = fetch::get(
            &self.engine,
            &request.url,
            self.config.request_timeout,
            self.config.max_body,
        )
        .await?;
        let success = (200..300).contains(&fetched.status);
        if success && fetched.body.is_empty() {
            return Err(Error::Empty);
        }
        let body = Arc::new(fetched.body);
        let stored = request.disk_policy.write && is_cacheable(fetched.status);
        if stored {
            let (disk, write) = (self.disk.clone(), key.clone());
            let status = fetched.status;
            let cached = success.then(|| Arc::clone(&body));
            blocking(move || {
                disk.write(
                    &write,
                    status,
                    cached.as_deref().map_or(&[][..], Vec::as_slice),
                )
            })
            .await?
            .map_err(Error::Storage)?;
        }
        if !success {
            return Err(Error::Status(fetched.status));
        }
        Ok(Bytes {
            data: body,
            origin: Origin::Network,
            disk_key: stored.then_some(key),
        })
    }

    /// Decodes `data` into a cache entry.
    async fn decode(
        &self,
        request: &Request,
        data: Arc<Vec<u8>>,
        disk_key: Option<String>,
    ) -> Result<Arc<Entry>, Error> {
        let options = options(&self.config, request);
        let platform = self.platform.clone();
        let allow_rgb565 = self.config.allow_rgb565();
        blocking(move || {
            let owned = Arc::try_unwrap(data).unwrap_or_else(|shared| (*shared).clone());
            let content = decode_with(owned, &options, platform.as_deref())?;
            let pixels = pixel_format(&content, allow_rgb565);
            let size = entry_size(&content, pixels);
            let residency = content.residency;
            Ok::<_, Error>(Arc::new(Entry {
                image: Image::new(content),
                pixels,
                residency,
                disk_key,
                size,
            }))
        })
        .await?
    }

    /// Deletes `thumb.jpg` from `directory`.
    pub(super) async fn delete_old(&self, directory: &Arc<dyn Directory>) -> Result<(), Error> {
        let directory = Arc::clone(directory);
        blocking(move || directory.delete(OLD_NAME))
            .await?
            .map_err(Error::Storage)
    }
}

/// The result of a request that only warms the disk cache.
fn warmed(request: &Request, origin: Origin, disk_key: Option<String>) -> Loaded {
    Loaded {
        image: None,
        pixels: PixelFormat::Rgba8888,
        origin,
        memory_key: None,
        disk_key,
        clip: request.clip,
        crossfade_millis: None,
    }
}

fn loaded(
    request: &Request,
    entry: &Arc<Entry>,
    origin: Origin,
    memory_key: Option<String>,
) -> Loaded {
    Loaded {
        image: Some(Arc::clone(&entry.image)),
        pixels: entry.pixels,
        origin,
        memory_key,
        disk_key: entry.disk_key.clone(),
        clip: request.clip,
        crossfade_millis: None,
    }
}
