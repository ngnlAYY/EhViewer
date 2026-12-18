//! The thumbnail and image loader over the services.

use std::io;
use std::sync::Arc;

use ehviewer_domain::thumbnail_flow::is_local_cover_key;
use ehviewer_download::Library;
use ehviewer_engine::Engine;
use ehviewer_reader::decode::PlatformDecoder;
use ehviewer_spider::{BlobCache, Directory};
use ehviewer_thumbnail::downloaded::Galleries;
use ehviewer_thumbnail::loader::{Config, Services, Thumbnails};
use ehviewer_thumbnail::memory::MemoryBudget;
use ehviewer_thumbnail::request::{Download, Request};

use crate::services::Environment;

/// The loader of thumbnails and images, and the download directories it
/// reads from and writes to.
#[derive(Clone)]
pub struct Images {
    loader: Thumbnails,
    library: Arc<Library>,
    budget: MemoryBudget,
}

impl Images {
    /// A loader over `engine` and the disk cache `cache`, for the device of
    /// `environment`: the memory cache is a quarter of the heap (15% on a low-RAM device), and the
    /// thumbnails of downloaded galleries live in the download directories of
    /// `library`.
    pub(in crate::services) fn new(
        environment: &Environment,
        engine: Engine,
        cache: Arc<dyn BlobCache>,
        library: Arc<Library>,
        platform: Option<Arc<dyn PlatformDecoder>>,
    ) -> Self {
        let budget = MemoryBudget::plan(environment.app_max_memory, environment.low_ram);
        let config = Config::new(environment.device, budget);
        let loader = Thumbnails::new(
            config,
            Services {
                engine,
                cache,
                galleries: Arc::new(Downloaded {
                    library: Arc::clone(&library),
                }),
                platform,
            },
        );
        Self {
            loader,
            library,
            budget,
        }
    }

    /// The size of the memory cache of decoded images.
    #[must_use]
    pub const fn memory_budget(&self) -> MemoryBudget {
        self.budget
    }

    /// The loader.
    #[must_use]
    pub fn loader(&self) -> &Thumbnails {
        &self.loader
    }

    /// The request for the cover of gallery `gid` stored under `key`, with
    /// the gallery's download when it has one.
    #[must_use]
    pub fn cover(&self, key: &str, gid: i64, ex_hentai: bool) -> Request {
        let download = self.library.item(gid).map(|item| Download {
            gid,
            dirname: item.dirname,
            stored_key: item.gallery.thumb_key,
            first_page: is_local_cover_key(key),
        });
        Request::gallery(key, ex_hentai, download)
    }
}

/// The download directories of the library.
struct Downloaded {
    library: Arc<Library>,
}

impl Galleries for Downloaded {
    fn directory(&self, dirname: &str) -> io::Result<Option<Arc<dyn Directory>>> {
        self.library.location().directory(dirname, false)
    }

    fn record_thumb_key(&self, gid: i64, key: &str) -> io::Result<()> {
        self.library
            .set_thumbnail_key(gid, key)
            .map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests;
