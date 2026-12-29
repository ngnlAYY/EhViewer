use std::collections::{BTreeSet, HashMap};
use std::io;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_effects::request::Uri;
use ehviewer_locks::Locked as _;
use ehviewer_reader::decode::{Decoder, Error as DecodeError, Rendition, View};
use ehviewer_reader::loader::{Config, PageLoader, PageSource, ReadProgress};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::{Content, Format, Frame, Residency, Size};

use super::Queue;
use crate::env::{Archive, Failure, Locked, Opened, Platform, Readers, Work};
use crate::reader::{Choice, Flag, ReaderSettings, Setting};

#[derive(Debug, Default)]
pub(crate) struct Pages {
    pub stored: Mutex<BTreeSet<usize>>,
    /// The pages fetched, with the force and original flags.
    pub fetched: Mutex<Vec<(usize, bool, bool)>>,
    pub closed: AtomicBool,
    /// The border-cropping switches the decoder was given.
    pub cropped: Mutex<Vec<bool>>,
    /// The views the decoder was given.
    pub views: Mutex<Vec<View>>,
    /// Whether the loader looked for a page to decode before it had a view.
    pub sought_without_view: AtomicBool,
}

impl Pages {
    pub fn store(&self, loader: &PageLoader, index: usize) {
        self.stored.locked().insert(index);
        loader.notify_source_ready(index);
    }
}

struct Source {
    count: usize,
    pages: Arc<Pages>,
}

impl PageSource for Source {
    fn page_count(&self) -> usize {
        self.count
    }

    fn title(&self) -> String {
        "Title".to_owned()
    }

    fn extension(&self, _index: usize) -> Option<String> {
        Some("PNG".to_owned())
    }

    fn stored(&self, index: usize) -> bool {
        if self.pages.views.locked().is_empty() {
            self.pages.sought_without_view.store(true, Ordering::SeqCst);
        }
        self.pages.stored.locked().contains(&index)
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        Ok(vec![u8::try_from(index).unwrap_or(0)])
    }

    fn fetch(&self, _loader: &PageLoader, index: usize, force: bool, original: bool) {
        if force {
            self.pages.stored.locked().remove(&index);
        }
        self.pages.fetched.locked().push((index, force, original));
    }

    fn prefetch(&self, _loader: &PageLoader, _pages: &[usize], _alive: &RangeInclusive<usize>) {}

    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        out.write_all(format!("page {index}").as_bytes()).is_ok()
    }

    fn close(&self) {
        self.pages.closed.store(true, Ordering::SeqCst);
    }
}

#[derive(Debug)]
struct Pixel(Arc<Pages>);

impl Decoder for Pixel {
    fn set_crop_border(&self, crop: bool) {
        self.0.cropped.locked().push(crop);
    }

    fn set_view(&self, view: View) {
        self.0.views.locked().push(view);
    }

    fn decode(&self, _source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
        Ok(Content {
            width: 1,
            height: 1,
            layout: Size {
                width: 1,
                height: 1,
            },
            source: Size {
                width: 1,
                height: 1,
            },
            format: Format::Png,
            residency: Residency::Software,
            frames: vec![Frame {
                rgba: vec![0; 4],
                duration: Duration::ZERO,
            }],
            playback: None,
            plays: None,
        })
    }
}

/// A loader over `count` pages that are stored only when the test says so.
pub(crate) fn loader(
    count: usize,
    gallery_id: Option<i64>,
    start: usize,
) -> (PageLoader, Arc<Pages>) {
    let pages = Arc::new(Pages::default());
    let mut config = Config::new(
        MemoryPolicy::plan(1 << 28, 0, false),
        Arc::new(Pixel(Arc::clone(&pages))),
    );
    config.gallery_id = gallery_id;
    config.start_page = start;
    config.prefetch_pages = 1;
    let source = Source {
        count,
        pages: Arc::clone(&pages),
    };
    (PageLoader::new(source, config).expect("pages"), pages)
}

pub(crate) async fn decoded(loader: &PageLoader, index: usize) {
    let mut status = loader.pages()[index].subscribe();
    status
        .wait_for(|status| matches!(status, PageStatus::Ready(_)))
        .await
        .expect("the page decodes");
}

/// The password of a locked archive that opens.
pub(crate) const PASSWORD: &str = "open sesame";

struct Prompt {
    loader: Mutex<Option<PageLoader>>,
}

impl Locked for Prompt {
    fn try_password(&self, password: String) -> Work<Result<bool, Failure>> {
        Box::pin(async move {
            if password.contains('\0') {
                Err(Failure::new("bad password"))
            } else {
                Ok(password == PASSWORD)
            }
        })
    }

    fn open(&self) -> Work<Result<PageLoader, Failure>> {
        let loader = self.loader.locked().take();
        Box::pin(async move { loader.ok_or_else(|| Failure::new("opened before")) })
    }
}

/// A locked archive that opens `loader` with [`PASSWORD`].
pub(crate) fn locked(loader: PageLoader) -> Archive {
    Archive::Locked(Arc::new(Prompt {
        loader: Mutex::new(Some(loader)),
    }))
}

pub(crate) struct ScriptedReaders {
    pub galleries: Queue<Result<Opened, Failure>>,
    pub archives: Queue<Result<Archive, Failure>>,
    pub images: Queue<Option<Uri>>,
    pub settings: Mutex<ReaderSettings>,
    pub platform: Mutex<Platform>,
    pub opened: Mutex<Vec<(i64, String, i32)>>,
    pub archived: Mutex<Vec<String>>,
    pub stored: Mutex<Vec<Setting>>,
    pub progress: Mutex<Vec<ReadProgress>>,
    /// The documents the platform shows by another name than their address.
    pub shown: Mutex<HashMap<String, String>>,
}

impl Default for ScriptedReaders {
    fn default() -> Self {
        Self {
            galleries: Queue::default(),
            archives: Queue::default(),
            images: Queue::default(),
            settings: Mutex::new(ReaderSettings::read(
                Flag::default_value,
                Choice::default_value,
            )),
            platform: Mutex::new(Platform {
                scoped_storage: true,
                announces_copy: true,
            }),
            opened: Mutex::default(),
            archived: Mutex::default(),
            stored: Mutex::default(),
            progress: Mutex::default(),
            shown: Mutex::default(),
        }
    }
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "the queue of answers carries the host's result"
)]
pub(crate) fn opened(loader: PageLoader, gallery: GalleryItemSummary) -> Result<Opened, Failure> {
    Ok(Opened { loader, gallery })
}

impl Readers for ScriptedReaders {
    fn open_gallery(
        &self,
        gallery_id: i64,
        token: String,
        page: i32,
    ) -> Work<Result<Opened, Failure>> {
        self.opened.locked().push((gallery_id, token, page));
        let answer = self.galleries.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn open_archive(&self, source: String) -> Work<Result<Archive, Failure>> {
        self.archived.locked().push(source);
        let answer = self.archives.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn settings(&self) -> ReaderSettings {
        *self.settings.locked()
    }

    fn store(&self, setting: Setting) {
        self.settings.locked().apply(setting);
        self.stored.locked().push(setting);
    }

    fn platform(&self) -> Platform {
        *self.platform.locked()
    }

    fn provide_image(&self, _loader: PageLoader, _index: usize) -> Work<Option<Uri>> {
        let answer = self.images.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn shown_document(&self, document: &Uri) -> String {
        let address = document.as_str();
        let shown = self.shown.locked().get(address).cloned();
        shown.unwrap_or_else(|| address.to_owned())
    }

    fn now(&self) -> i64 {
        1_000
    }

    fn save_progress(&self, progress: ReadProgress) {
        self.progress.locked().push(progress);
    }
}
