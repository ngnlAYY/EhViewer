//! The gallery page loader: the pages of a gallery fetched by the spider's
//! [`Queen`] in reader mode.
//!
//! The loader holds a read reference of the gallery's queen from the
//! [`Registry`] until it closes or drops. The queen's events drive the pages:
//! download progress sets the loading state, a stored page is decoded when the
//! reader needs it and a failed page fails. The queen hears which page is on
//! screen, so it fetches that page and the ones around it first.

use std::io;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_domain::gallery_rules::suitable_title;
use ehviewer_spider::event::PageState;
use ehviewer_spider::{Event, Gallery, Mode, PageError, Queen, Registry};
use thiserror::Error;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use crate::loader::{self, Config, PageLoader, PageSource};
use ehviewer_locks::Locked;

/// Why a gallery loader cannot be opened.
#[derive(Debug, Error)]
pub enum OpenError {
    /// The spider refused the gallery or could not resolve its pages.
    #[error(transparent)]
    Spider(#[from] ehviewer_spider::Error),
    /// The loader cannot be built.
    #[error(transparent)]
    Loader(#[from] loader::Error),
}

/// The page source of a gallery. It holds a read reference of the gallery's
/// queen until it closes or drops.
pub struct EhPageLoader {
    registry: Arc<Registry>,
    queen: Arc<Queen>,
    title: String,
    /// How many pages ahead of the shown one the loader preloads.
    window: usize,
    handle: Handle,
    pump: Mutex<Option<JoinHandle<()>>>,
    /// Whether the read reference was given back.
    released: AtomicBool,
}

impl EhPageLoader {
    /// Takes a read reference of the gallery's queen, waits for its page count
    /// and builds the loader. The reference is released when the loader
    /// closes or drops.
    ///
    /// # Errors
    /// [`OpenError`] when the queen cannot be obtained or has no pages.
    pub async fn open(
        registry: Arc<Registry>,
        gallery: Gallery,
        prefer_japanese_title: bool,
        mut config: Config,
    ) -> Result<PageLoader, OpenError> {
        let title = suitable_title(
            Some(&gallery.summary.title),
            gallery.summary.title_japanese.as_deref(),
            prefer_japanese_title,
        )
        .to_owned();
        config.gallery_id = Some(gallery.summary.gallery_id);
        let queen = registry.obtain(gallery, Mode::Read)?;
        // The source gives the reference back when it drops, also with this
        // future when the caller stops waiting.
        let source = Self {
            registry,
            queen,
            title,
            window: usize::try_from(config.prefetch_pages).unwrap_or(usize::MAX),
            handle: Handle::current(),
            pump: Mutex::new(None),
            released: AtomicBool::new(false),
        };
        if let Err(error) = source.queen.await_ready().await {
            if let Some(release) = source.release() {
                // The task has no result, and logs its own failure.
                let _ended = release.await;
            }
            return Err(error.into());
        }
        PageLoader::new(source, config).map_err(OpenError::from)
    }

    /// Gives the read reference back in a task of its own, so a caller that
    /// stops waiting does not cut the queen's stop short; `None` when it was
    /// given back before.
    fn release(&self) -> Option<JoinHandle<()>> {
        if self.released.swap(true, Ordering::SeqCst) {
            return None;
        }
        let (registry, queen) = (Arc::clone(&self.registry), Arc::clone(&self.queen));
        Some(self.handle.spawn(async move {
            if let Err(error) = registry.release(&queen, Mode::Read, false).await {
                log::warn!("gallery reference not released: {error}");
            }
        }))
    }
}

impl Drop for EhPageLoader {
    fn drop(&mut self) {
        drop(self.release());
    }
}

impl PageSource for EhPageLoader {
    fn page_count(&self) -> usize {
        self.queen.size()
    }

    fn title(&self) -> String {
        self.title.clone()
    }

    fn extension(&self, index: usize) -> Option<String> {
        self.queen.extension(index)
    }

    fn stored(&self, index: usize) -> bool {
        self.queen.page_state(index) == PageState::Finished
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        self.queen.page_image(index).map(|image| image.data)
    }

    fn fetch(&self, loader: &PageLoader, index: usize, force: bool, original: bool) {
        if let Err(error) = self.queen.request(index, force, original) {
            loader.notify_failed(index, Some(PageError::plain(error.to_string())));
        }
    }

    fn prefetch(&self, _loader: &PageLoader, pages: &[usize], alive: &RangeInclusive<usize>) {
        if let Err(error) = self.queen.preload(pages, alive) {
            log::debug!("preload skipped: {error}");
        }
    }

    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        self.queen.save(index, out)
    }

    fn show(&self, index: usize) {
        self.queen.show(index, self.window);
    }

    fn attach(&self, loader: &PageLoader) {
        let mut events = self.queen.subscribe();
        let loader = loader.downgrade();
        let pump = self.handle.spawn(async move {
            while let Some(event) = events.recv().await {
                let Some(loader) = loader.upgrade() else {
                    break;
                };
                match event {
                    Event::Download {
                        index,
                        content_length,
                        received,
                        ..
                    } => {
                        loader.notify_arrival(index);
                        if let Some(length) = content_length.filter(|length| *length > 0) {
                            #[allow(
                                clippy::cast_precision_loss,
                                reason = "a progress fraction needs no more than float precision"
                            )]
                            loader.notify_percent(index, received as f32 / length as f32);
                        }
                    }
                    Event::PageReady { index } | Event::PageSuccess { index, .. } => {
                        loader.notify_source_ready(index);
                    }
                    Event::PageFailure { index, error, .. } => {
                        loader.notify_failed(index, error);
                    }
                    _ => {}
                }
            }
        });
        *self.pump.locked() = Some(pump);
    }

    fn close(&self) {
        if let Some(pump) = self.pump.locked().take() {
            pump.abort();
        }
        drop(self.release());
    }
}
