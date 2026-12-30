//! The gallery page loader: the pages of a gallery fetched by the spider's
//! [`Queen`] in reader mode.
//!
//! The loader holds a read reference of the gallery's queen from the
//! [`Registry`] until it closes. The queen's events drive the pages: download
//! progress sets the loading state, a stored page is decoded when the reader
//! needs it and a failed page fails. The queen hears which page is on screen,
//! so it fetches that page and the ones around it first.

use std::io;
use std::ops::RangeInclusive;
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

/// A read reference of a queen that is given back when the guard drops armed.
struct Held {
    registry: Arc<Registry>,
    queen: Arc<Queen>,
    handle: Handle,
    armed: bool,
}

impl Held {
    fn new(registry: Arc<Registry>, queen: Arc<Queen>) -> Self {
        Self {
            registry,
            queen,
            handle: Handle::current(),
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let (registry, queen) = (Arc::clone(&self.registry), Arc::clone(&self.queen));
        drop(self.handle.spawn(async move {
            // A reference that is not held has nothing to give back.
            let _released = registry.release(&queen, Mode::Read, false).await;
        }));
    }
}

/// The page source of a gallery.
pub struct EhPageLoader {
    registry: Arc<Registry>,
    queen: Arc<Queen>,
    title: String,
    /// How many pages ahead of the shown one the loader preloads.
    window: usize,
    handle: Handle,
    pump: Mutex<Option<JoinHandle<()>>>,
}

impl EhPageLoader {
    /// Takes a read reference of the gallery's queen, waits for its page count
    /// and builds the loader. The reference is released when the loader
    /// closes.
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
        let source = Self {
            registry: Arc::clone(&registry),
            queen: Arc::clone(&queen),
            title,
            window: usize::try_from(config.prefetch_pages).unwrap_or(usize::MAX),
            handle: Handle::current(),
            pump: Mutex::new(None),
        };
        // A caller that stops waiting drops this future; the guard gives the
        // reference back then, since no loader will close.
        let mut held = Held::new(Arc::clone(&registry), Arc::clone(&queen));
        let opened = match queen.await_ready().await {
            Ok(_) => PageLoader::new(source, config).map_err(OpenError::from),
            Err(error) => Err(OpenError::from(error)),
        };
        held.disarm();
        if opened.is_err() {
            registry.release(&queen, Mode::Read, false).await?;
        }
        opened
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
        let (registry, queen) = (Arc::clone(&self.registry), Arc::clone(&self.queen));
        self.handle.spawn(async move {
            if let Err(error) = registry.release(&queen, Mode::Read, false).await {
                log::warn!("gallery reference not released: {error}");
            }
        });
    }
}
