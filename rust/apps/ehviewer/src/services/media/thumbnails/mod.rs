//! The thumbnail and image loader over the services.

use std::io;
use std::sync::{Arc, Mutex};

use ehviewer_data::settings::TypedRead;
use ehviewer_domain::settings::catalog;
use ehviewer_domain::thumbnail_flow::is_local_cover_key;
use ehviewer_download::Library;
use ehviewer_engine::Engine;
use ehviewer_locks::Locked;
use ehviewer_reader::decode::PlatformDecoder;
use ehviewer_reader::picture::Image;
use ehviewer_spider::{BlobCache, Directory};
use ehviewer_thumbnail::downloaded::Galleries;
use ehviewer_thumbnail::error::Error;
use ehviewer_thumbnail::loader::{Config, Services, Thumbnails};
use ehviewer_thumbnail::memory::MemoryBudget;
use ehviewer_thumbnail::request::{Download, Request};

use crate::services::{Environment, Services as Application};

/// The loader of thumbnails and images, and the download directories it
/// reads from and writes to.
#[derive(Clone)]
pub struct Images {
    loader: Thumbnails,
    library: Arc<Library>,
    budget: MemoryBudget,
    /// The avatar address a profile refresh was made for, so one that stays
    /// missing is not refreshed again.
    outdated: Arc<Mutex<Option<String>>>,
}

impl Images {
    /// A loader over `engine` and the disk cache `cache`, for the device of
    /// `environment`: the UI's image cache may use a quarter of the heap (15% on a low-RAM device),
    /// and the thumbnails of downloaded galleries live in the download directories of
    /// `library`.
    pub(in crate::services) fn new(
        environment: &Environment,
        engine: Engine,
        cache: Arc<dyn BlobCache>,
        library: Arc<Library>,
        platform: Option<Arc<dyn PlatformDecoder>>,
    ) -> Self {
        let budget = MemoryBudget::plan(environment.app_max_memory, environment.low_ram);
        let config = Config::new(environment.device);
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
            outdated: Arc::default(),
        }
    }

    /// The size of the UI's cache of decoded images.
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
        let download = self.library.with_item(gid, |item| Download {
            gid,
            dirname: item.dirname.clone(),
            stored_key: item.gallery.thumb_key.clone(),
            first_page: is_local_cover_key(key),
        });
        Request::gallery(key, ex_hentai, download)
    }
}

impl Application {
    /// Loads the picture at `address`, such as the account's avatar. The
    /// stored avatar that answers 404 is out of date: the profile is read
    /// again and stored, and the avatar it names is loaded in its place.
    ///
    /// # Errors
    /// Why the picture could not be loaded.
    pub async fn picture(&self, address: String) -> Result<Option<Arc<Image>>, Error> {
        let images = self.images.loader();
        let loaded = images.load(&Request::url(address.as_str())).await;
        let Some(status) = loaded.as_ref().err().map(Error::status) else {
            return loaded;
        };
        let refreshed_before = self.images.outdated.locked().as_ref() == Some(&address);
        if refreshed_before
            || self.avatar().as_ref() != Some(&address)
            || !self.session.avatar_failed(&self.data, status).await
        {
            return loaded;
        }
        let next = self.avatar().filter(|next| *next != address);
        *self.images.outdated.locked() = Some(address);
        match next {
            Some(next) => images.load(&Request::url(next)).await,
            None => loaded,
        }
    }

    /// The stored address of the account's avatar.
    fn avatar(&self) -> Option<String> {
        self.settings
            .with(|preferences| preferences.text(catalog::AVATAR).map(str::to_owned))
            .ok()
            .flatten()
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
