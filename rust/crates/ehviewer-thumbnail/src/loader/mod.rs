//! The loader: downloaded thumbnail, disk cache, network and decoding.
//!
//! A request with a download directory reads or writes the thumbnail file
//! there. Every route ends in the same steps: the bytes (that file, or the disk
//! cache and then the network), then decoding.
//!
//! - `produce`: those steps.
//! - `downloaded`: the download directory route.
//! - `cover`: the cover taken from a first page.
//! - `decode`: the decoder options of a request.

mod cover;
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
use tokio::sync::Semaphore;

use crate::disk::Disk;
use crate::downloaded::Galleries;
use crate::error::Error;
use crate::flight::Flights;
use crate::request::Request;

const MAX_BODY: usize = 128 * 1024 * 1024;

/// How the loader is set up.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// The API level and the display, which the decoding decisions read.
    pub device: Device,
    /// How long one fetch may take; `None` is no limit.
    pub request_timeout: Option<Duration>,
    /// The most bytes of one response body.
    pub max_body: usize,
}

impl Config {
    /// The application's configuration: the client's request timeout.
    #[must_use]
    pub fn new(device: Device) -> Self {
        Self {
            device,
            request_timeout: CLIENT_TIMEOUTS.request_millis.map(Duration::from_millis),
            max_body: MAX_BODY,
        }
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

/// The thumbnail and image loader.
///
/// Clones share the disk cache and the loads in progress.
#[derive(Clone)]
pub struct Thumbnails {
    shared: Arc<Shared>,
}

pub(crate) struct Shared {
    config: Config,
    engine: Engine,
    disk: Disk,
    flights: Arc<Flights>,
    galleries: Arc<dyn Galleries>,
    platform: Option<Arc<dyn PlatformDecoder>>,
    /// The turns of the first pages that decode.
    covers: Arc<Semaphore>,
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
                flights: Arc::default(),
                galleries: services.galleries,
                platform: services.platform,
                covers: Arc::new(Semaphore::new(cover::COVER_DECODES)),
            }),
        }
    }

    /// Loads the image of `request`; `None` when the request only warms the
    /// disk cache.
    ///
    /// Requests of one disk key take turns at the disk cache, so those that
    /// come during a fetch read there what it stored, and fetch at the same
    /// time when it stored nothing; they decode at the same time. Dropping the
    /// future cancels the request and lets the next one of its key run.
    ///
    /// # Errors
    /// [`Error`] with the reason.
    pub async fn load(&self, request: &Request) -> Result<Option<Arc<Image>>, Error> {
        self.shared
            .routed(request)
            .await
            .inspect_err(|error| log::error!("image request failed: {error}"))
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Task)
}
