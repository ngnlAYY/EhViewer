//! What a queen is built from: settings and services.

use std::sync::Arc;
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;

use crate::storage::{BlobCache, Downloads};

/// The clocks of a transfer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timing {
    /// How long a request may take until its response head arrives.
    pub connect: Duration,
    /// The length of the rolling window the transfer speed is measured over.
    pub speed_window: Duration,
    /// How often the speed is compared with the configured level.
    pub speed_sample: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            speed_window: Duration::from_secs(2),
            speed_sample: Duration::from_secs(1),
        }
    }
}

/// The settings a queen reads.
#[derive(Clone, Debug)]
pub struct Config {
    /// The gallery site the requests address.
    pub site: GallerySite,
    /// The most pages fetched at once; zero is one.
    pub threads: usize,
    /// The least time between two page requests of the gallery.
    pub delay: Duration,
    /// The speed exponent below which a transfer times out: the speed is
    /// 2^level KiB/s, and level 3 disables the watchdog.
    pub timeout_speed_level: i32,
    /// Whether original images are requested for every page.
    pub download_original: bool,
    /// Whether the account can read page tokens from the multi-page viewer.
    pub mpv_available: bool,
    /// The clocks of a transfer.
    pub timing: Timing,
}

impl Config {
    /// The application's settings for `site`: three workers, a second between
    /// requests, speed level 6, resized images and the application's clocks.
    #[must_use]
    pub fn new(site: GallerySite) -> Self {
        Self {
            site,
            threads: 3,
            delay: Duration::from_secs(1),
            timeout_speed_level: 6,
            download_original: false,
            mpv_available: false,
            timing: Timing::default(),
        }
    }
}

/// Reads the settings a queen follows, at the moment it needs them: every
/// call returns the settings as they are stored now.
pub type Source = Arc<dyn Fn() -> Config + Send + Sync>;

impl Config {
    /// A source that always returns these settings.
    #[must_use]
    pub fn fixed(self) -> Source {
        Arc::new(move || self.clone())
    }
}

/// The collaborators of a queen.
#[derive(Clone)]
pub struct Services {
    /// The engine every site request and transfer goes through.
    pub engine: Engine,
    /// Where galleries are downloaded.
    pub downloads: Arc<dyn Downloads>,
    /// The cache of pages that are only being read.
    pub image_cache: Arc<dyn BlobCache>,
    /// The cache of the metadata files.
    pub info_cache: Arc<dyn BlobCache>,
}
