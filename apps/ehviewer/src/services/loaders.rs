//! The reader's page loaders, built over the services.

use std::sync::Arc;

use ehviewer_reader::archive::{ArchiveError, ArchiveFile, ArchivePageLoader, Opening};
use ehviewer_reader::decode::{DecodeOptions, Decoder, Device, PlatformDecoder, StandardDecoder};
use ehviewer_reader::eh::{EhPageLoader, OpenError};
use ehviewer_reader::loader::{Config, PageLoader};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_spider::{Gallery, Registry};

use super::startup::Startup;

/// Builds the page loaders of a gallery and of an archive with the reader's
/// settings.
#[derive(Clone)]
pub struct Loaders {
    registry: Arc<Registry>,
    memory: MemoryPolicy,
    decoder: Arc<dyn Decoder>,
    preload_pages: u32,
    japanese_title: bool,
}

impl Loaders {
    /// Loaders over `registry` for `device`: the decoder follows the device and
    /// the hardware threshold and border setting, and hands the formats only
    /// the platform reads to `platform` when the device has a decoder; the
    /// image cache follows the memory of the heap and of the device
    /// (non-positive when unknown).
    #[must_use]
    pub fn new(
        registry: Arc<Registry>,
        startup: &Startup,
        device: Device,
        memory: (i64, i64),
        platform: Option<Arc<dyn PlatformDecoder>>,
    ) -> Self {
        let options =
            DecodeOptions::for_device(device, startup.hardware_threshold, startup.crop_borders);
        let decoder = StandardDecoder::new(options);
        let decoder = match platform {
            Some(platform) => decoder.with_platform(platform),
            None => decoder,
        };
        Self {
            registry,
            memory: MemoryPolicy::plan(memory.0, memory.1),
            decoder: Arc::new(decoder),
            preload_pages: startup.preload_pages,
            japanese_title: startup.japanese_title,
        }
    }

    /// The loader configuration: the preload window, the image cache and the
    /// decoder.
    #[must_use]
    pub fn config(&self) -> Config {
        let mut config = Config::new(self.memory, Arc::clone(&self.decoder));
        config.prefetch_pages = self.preload_pages;
        config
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
        let mut config = self.config();
        config.start_page = start_page;
        EhPageLoader::open(
            Arc::clone(&self.registry),
            gallery,
            self.japanese_title,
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
}

#[cfg(test)]
mod tests;
