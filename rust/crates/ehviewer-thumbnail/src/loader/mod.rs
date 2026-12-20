//! The loader: merge, downloaded thumbnail, memory cache, disk cache, network
//! and decoding.
//!
//! A request first takes its turn at its memory key (requests without one load
//! at once). A request with a download directory then reads or writes the
//! thumbnail file there. Every route ends in the same steps: the memory cache,
//! then the bytes (the disk cache, then the network), then decoding, then the
//! memory cache again. A request without a memory key that reads the disk
//! cache takes its turn at its disk key while it gets the bytes.
//!
//! - `produce`: those steps.
//! - `downloaded`: the download directory route.
//! - `decode`: the decoder options and the pixel format of a request.

mod decode;
mod downloaded;
mod produce;

use std::sync::Arc;
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_net::http_defaults::CLIENT_TIMEOUTS;
use ehviewer_reader::decode::{Device, PlatformDecoder};
use ehviewer_reader::picture::Image;
use ehviewer_spider::BlobCache;

use crate::disk::Disk;
use crate::downloaded::Galleries;
use crate::error::{Error, Failed};
use crate::flight::Flights;
use crate::memory::{MemoryBudget, MemoryCache};
use crate::request::{Clip, Request};

/// The API level from which pixels never use the 16-bit format.
const SDK_FULL_COLOR: u32 = 26;

/// The most bytes of one response body.
const MAX_BODY: usize = 128 * 1024 * 1024;

/// The first Android trim level at which the application is in the background.
const TRIM_UI_HIDDEN: u32 = 20;

/// The first trim level at which the application is cached and may be killed.
const TRIM_BACKGROUND: u32 = 40;

/// The first trim level at which the foreground application runs low.
const TRIM_RUNNING_LOW: u32 = 10;

/// How the loader is set up.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// The API level and the display, which the decoding decisions read.
    pub device: Device,
    /// The size of the memory cache.
    pub memory: MemoryBudget,
    /// How long one fetch may take; `None` is no limit.
    pub request_timeout: Option<Duration>,
    /// The most bytes of one response body.
    pub max_body: usize,
}

impl Config {
    /// The application's configuration: the client's request timeout.
    #[must_use]
    pub fn new(device: Device, memory: MemoryBudget) -> Self {
        Self {
            device,
            memory,
            request_timeout: CLIENT_TIMEOUTS.request_millis.map(Duration::from_millis),
            max_body: MAX_BODY,
        }
    }

    /// Whether still images without alpha may use 16 bits per pixel: the
    /// devices before API 26, which have no hardware bitmaps.
    #[must_use]
    pub fn allow_rgb565(&self) -> bool {
        self.device.sdk < SDK_FULL_COLOR
    }
}

/// What the loader works with.
pub struct Services {
    /// The engine whose transport fetches, with the site's cookies.
    pub engine: Engine,
    /// The disk cache of fetched bytes.
    pub cache: Arc<dyn BlobCache>,
    /// The download directories.
    pub galleries: Arc<dyn Galleries>,
    /// The platform's decoder for the formats the loader does not read.
    pub platform: Option<Arc<dyn PlatformDecoder>>,
}

/// Where the pixels of a loaded image are stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PixelFormat {
    /// Four bytes per pixel.
    Rgba8888,
    /// Two bytes per pixel: a still image without alpha, where the loader
    /// allows it.
    Rgb565,
}

/// Where the image came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    /// The memory cache held it.
    MemoryCache,
    /// Another request of the same key loaded it while this one waited.
    Memory,
    /// The disk cache or a file held its bytes.
    Disk,
    /// The network delivered its bytes.
    Network,
}

/// A loaded image.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The decoded image; `None` when the request only warms the disk cache.
    pub image: Option<Arc<Image>>,
    /// How the pixels are stored.
    pub pixels: PixelFormat,
    /// Where the image came from.
    pub origin: Origin,
    /// The memory cache key the image is stored under.
    pub memory_key: Option<String>,
    /// The disk cache key the bytes are stored under.
    pub disk_key: Option<String>,
    /// The part of the image a sprite preview draws.
    pub clip: Option<Clip>,
    /// The crossfade into the image in milliseconds; `None` shows it at
    /// once, as an image from the memory cache is.
    pub crossfade_millis: Option<u32>,
}

/// The thumbnail and image loader.
///
/// Clones share the caches and the loads in progress.
#[derive(Clone)]
pub struct Thumbnails {
    shared: Arc<Shared>,
}

/// The state every load shares.
pub(crate) struct Shared {
    config: Config,
    engine: Engine,
    disk: Disk,
    memory: MemoryCache,
    flights: Arc<Flights>,
    galleries: Arc<dyn Galleries>,
    platform: Option<Arc<dyn PlatformDecoder>>,
}

impl Thumbnails {
    /// A loader over `services`.
    #[must_use]
    pub fn new(config: Config, services: Services) -> Self {
        Self {
            shared: Arc::new(Shared {
                config,
                engine: services.engine,
                disk: Disk::new(services.cache),
                memory: MemoryCache::new(config.memory),
                flights: Arc::default(),
                galleries: services.galleries,
                platform: services.platform,
            }),
        }
    }

    /// Loads the image of `request`.
    ///
    /// Requests with the same memory key run one after another, so the later
    /// ones find the image in the memory cache. Requests without a memory key
    /// that read the disk cache get their bytes one after another per disk
    /// key, so the later ones find the bytes in the disk cache, and decode at
    /// the same time. Dropping the future cancels the request and lets the
    /// next one of its key run.
    ///
    /// # Errors
    /// [`Failed`] with the reason, and the image to show in place of the
    /// requested one.
    pub async fn load(&self, request: &Request) -> Result<Loaded, Failed> {
        self.shared.merged(request).await.map_err(|error| {
            log::error!("image request failed: {error}");
            Failed::new(error)
        })
    }

    /// Reacts to the platform's memory pressure at Android trim `level`: at
    /// the background levels the memory cache is cleared, while the foreground
    /// runs low it is halved, and the levels between change nothing.
    pub fn trim_memory(&self, level: u32) {
        let memory = &self.shared.memory;
        match level {
            TRIM_BACKGROUND.. => memory.clear(),
            TRIM_RUNNING_LOW..TRIM_UI_HIDDEN => memory.trim_to(memory.size() / 2),
            _ => {}
        }
    }

    /// Drops every image of the memory cache.
    pub fn clear_memory(&self) {
        self.shared.memory.clear();
    }

    /// The bytes the memory cache occupies.
    #[must_use]
    pub fn memory_size(&self) -> u64 {
        self.shared.memory.size()
    }
}

impl Shared {
    async fn merged(&self, request: &Request) -> Result<Loaded, Error> {
        let mut loaded = match request.memory_cache_key() {
            Some(key) => {
                if let Some(hit) = self.cached_memory(request, key) {
                    return Ok(hit);
                }
                let _place = self.flights.enter(key).await;
                let mut loaded = self.routed(request).await?;
                if loaded.origin == Origin::MemoryCache {
                    loaded.origin = Origin::Memory;
                }
                loaded
            }
            None => self.routed(request).await?,
        };
        if loaded.origin != Origin::MemoryCache {
            loaded.crossfade_millis = request.crossfade_millis;
        }
        Ok(loaded)
    }
}

/// Runs blocking work off the async threads.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Task)
}
