//! The reader's page loaders, built over the services.

use ehviewer_domain::gallery_rules::suitable_title;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_locks::Locked;
use ehviewer_preferences::preferences::Preferences;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_reader::archive::{
    ArchiveError, ArchiveFile, ArchiveGallery, ArchivePageLoader, Opening,
};
use ehviewer_reader::decode::{DecodeOptions, Device, PlatformDecoder, StandardDecoder};
use ehviewer_reader::eh::{EhPageLoader, OpenError};
use ehviewer_reader::loader::{Config, PageLoader};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_reader::picture::Renderer;
use ehviewer_spider::{Gallery, Registry};

use crate::services::startup::Startup;

/// Builds the page loaders of a gallery and of an archive with the reader's
/// settings as they are stored when each loader is opened. Clones share the
/// renderer [`Loaders::render_with`] sets.
#[derive(Clone)]
pub struct Loaders {
    registry: Arc<Registry>,
    settings: SharedPreferences,
    device: Device,
    memory: MemoryPolicy,
    platform: Option<Arc<dyn PlatformDecoder>>,
    renderer: Arc<Mutex<Option<Arc<dyn Renderer>>>>,
    spool_directory: Option<PathBuf>,
}

impl Loaders {
    /// Loaders over `registry` for `device`: each loader's decoder follows the
    /// device and the hardware threshold and border settings of `settings`,
    /// and hands the formats only the platform reads to `platform` when the
    /// device has a decoder; the image cache and the decodes at once follow
    /// `memory`: the bytes of the heap and of the device (non-positive when
    /// unknown) and whether it is a low-RAM device. A setting that cannot be
    /// read gives its default.
    #[must_use]
    pub fn new(
        registry: Arc<Registry>,
        settings: SharedPreferences,
        device: Device,
        memory: (i64, i64, bool),
        platform: Option<Arc<dyn PlatformDecoder>>,
    ) -> Self {
        Self {
            registry,
            settings,
            device,
            memory: MemoryPolicy::plan(memory.0, memory.1, memory.2),
            platform,
            renderer: Arc::default(),
            spool_directory: None,
        }
    }

    /// Lets the archive loaders spool compressed containers into
    /// `directory`, the application's private cache directory.
    #[must_use]
    pub fn spooling_into(mut self, directory: PathBuf) -> Self {
        self.spool_directory = Some(directory);
        self
    }

    /// Gives the pixels of the still pages to `renderer`, in the loaders
    /// opened from now on.
    pub fn render_with(&self, renderer: Arc<dyn Renderer>) {
        *self.renderer.locked() = Some(renderer);
    }

    /// The device the loaders decode for.
    #[must_use]
    pub const fn device(&self) -> Device {
        self.device
    }

    fn startup(&self) -> Startup {
        let stored = self
            .settings
            .with(Startup::from_preferences)
            .map_err(crate::services::Error::Settings)
            .and_then(|startup| startup);
        stored.unwrap_or_else(|error| {
            log::warn!("reader settings unreadable: {error}");
            Startup::from_preferences(&Preferences::default())
                .expect("an empty file holds defaults")
        })
    }

    fn configured(&self, startup: &Startup) -> Config {
        let options = DecodeOptions::for_device(
            self.device,
            startup.hardware_threshold,
            startup.crop_borders,
        );
        let decoder = StandardDecoder::new(options);
        let decoder = match &self.platform {
            Some(platform) => decoder.with_platform(Arc::clone(platform)),
            None => decoder,
        };
        let mut config = Config::new(self.memory, Arc::new(decoder));
        config.prefetch_pages = startup.preload_pages;
        config.renderer.clone_from(&self.renderer.locked());
        config.spool_directory.clone_from(&self.spool_directory);
        config
    }

    /// The loader configuration: the preload window, the image cache, the
    /// decoder and the renderer.
    #[must_use]
    pub fn config(&self) -> Config {
        self.configured(&self.startup())
    }

    /// The loader of a gallery read through the spider, starting on
    /// `start_page`. Must be called inside a Tokio runtime.
    ///
    /// # Errors
    /// [`OpenError`] when the spider refuses the gallery or it has no pages.
    pub async fn gallery(
        &self,
        gallery: Gallery,
        start_page: usize,
    ) -> Result<PageLoader, OpenError> {
        let startup = self.startup();
        let mut config = self.configured(&startup);
        config.start_page = start_page;
        EhPageLoader::open(
            Arc::clone(&self.registry),
            gallery,
            startup.japanese_title,
            config,
        )
        .await
    }

    /// The loader of the archive `file`, trying `saved_passwords` when it is
    /// locked. Must be called inside a Tokio runtime.
    ///
    /// # Errors
    /// [`ArchiveError`] for an unreadable or unsupported archive.
    pub fn archive(
        &self,
        file: ArchiveFile,
        saved_passwords: &[String],
    ) -> Result<Opening, ArchiveError> {
        ArchivePageLoader::open(file, saved_passwords, self.config())
    }

    /// The loader of the archive `file` a download of `gallery` holds,
    /// starting on `start_page`; the pages keep the archive's order and the
    /// reading progress is the gallery's. A locked archive is tried with
    /// `saved_passwords`. Must be called inside a Tokio runtime.
    ///
    /// # Errors
    /// [`ArchiveError`] for an unreadable or unsupported archive.
    pub fn downloaded(
        &self,
        file: File,
        name: String,
        gallery: &GalleryItemSummary,
        start_page: usize,
        saved_passwords: &[String],
    ) -> Result<Opening, ArchiveError> {
        let startup = self.startup();
        let mut config = self.configured(&startup);
        config.start_page = start_page;
        let archive = ArchiveFile {
            file,
            name,
            gallery: Some(ArchiveGallery {
                id: gallery.gallery_id,
                title: suitable_title(
                    Some(&gallery.title),
                    gallery.title_japanese.as_deref(),
                    startup.japanese_title,
                )
                .to_owned(),
            }),
        };
        ArchivePageLoader::open(archive, saved_passwords, config)
    }
}

#[cfg(test)]
mod tests;
