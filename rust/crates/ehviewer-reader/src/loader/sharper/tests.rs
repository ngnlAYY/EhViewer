use std::fmt;
use std::io;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use ehviewer_image::decode::{Decoder, Error as DecodeError};
use ehviewer_image::picture::{Format, Frame, Residency, Size};

use super::*;
use crate::loader::{Config, PageSource, WeakPageLoader};
use crate::memory::MemoryPolicy;

/// How long an expected event may take: far longer than any test needs.
const PATIENCE: Duration = Duration::from_secs(60);

const FULL: Size = Size {
    width: 4,
    height: 6,
};

#[derive(Default)]
struct Bytes {
    gone: AtomicBool,
}

struct Source(Arc<Bytes>);

impl PageSource for Source {
    fn page_count(&self) -> usize {
        3
    }

    fn title(&self) -> String {
        String::new()
    }

    fn extension(&self, _index: usize) -> Option<String> {
        None
    }

    fn stored(&self, index: usize) -> bool {
        index < 2
    }

    fn open(&self, _index: usize) -> io::Result<Vec<u8>> {
        if self.0.gone.load(Ordering::SeqCst) {
            Err(io::Error::other("gone"))
        } else {
            Ok(Vec::new())
        }
    }

    fn fetch(&self, _loader: &PageLoader, _index: usize, _force: bool, _original: bool) {}

    fn prefetch(&self, _loader: &PageLoader, _pages: &[usize], _alive: &RangeInclusive<usize>) {}

    fn save(&self, _index: usize, _out: &mut dyn io::Write) -> bool {
        false
    }
}

/// What the next full decode does.
enum Full {
    /// Says it started and waits for the test.
    Gate(Sender<()>, Receiver<()>),
    Fail(DecodeError),
    Panic,
    Size(Size),
}

/// Reading renditions of half the full size and full ones as scripted.
#[derive(Default)]
struct Pictures {
    loader: OnceLock<WeakPageLoader>,
    script: Mutex<Vec<Full>>,
    full: AtomicUsize,
    /// Whether the reading rendition is the full one.
    plain: AtomicBool,
}

impl fmt::Debug for Pictures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pictures")
    }
}

fn picture(size: Size) -> Content {
    Content {
        width: size.width,
        height: size.height,
        layout: FULL,
        source: FULL,
        format: Format::Png,
        residency: Residency::Software,
        frames: vec![Frame {
            rgba: vec![0; (size.width * size.height * 4) as usize],
            duration: Duration::ZERO,
        }],
        playback: None,
        plays: Some(1),
    }
}

impl Decoder for Pictures {
    fn decode(&self, _source: Vec<u8>, rendition: Rendition) -> Result<Content, DecodeError> {
        if rendition == Rendition::Reading {
            let plain = self.plain.load(Ordering::SeqCst);
            let half = Size {
                width: FULL.width / 2,
                height: FULL.height / 2,
            };
            return Ok(picture(if plain { FULL } else { half }));
        }
        let loader = self.loader.get().and_then(WeakPageLoader::upgrade).unwrap();
        assert!(
            loader.inner.sharper.turn.try_lock().is_err(),
            "one full decode at a time"
        );
        self.full.fetch_add(1, Ordering::SeqCst);
        // The script is let go before the decode can panic.
        let next = self.script.lock().unwrap().pop();
        match next {
            Some(Full::Gate(started, release)) => {
                started.send(()).unwrap();
                release.recv_timeout(PATIENCE).unwrap();
                Ok(picture(FULL))
            }
            Some(Full::Fail(error)) => Err(error),
            Some(Full::Panic) => panic!("scripted decoder panic"),
            Some(Full::Size(size)) => Ok(picture(size)),
            None => Ok(picture(FULL)),
        }
    }
}

struct Rig {
    loader: PageLoader,
    pictures: Arc<Pictures>,
    bytes: Arc<Bytes>,
}

async fn ready(loader: &PageLoader, index: usize) -> u64 {
    let mut status = loader.pages()[index].subscribe();
    let status = tokio::time::timeout(
        PATIENCE,
        status.wait_for(|status| matches!(status, PageStatus::Ready(_))),
    )
    .await
    .unwrap()
    .unwrap();
    match &*status {
        PageStatus::Ready(image) => image.id(),
        _ => unreachable!("the status was waited for"),
    }
}

/// A loader whose viewer holds page 0, and its decoded image. `plain` makes
/// the reading rendition the full one.
async fn rig_with(plain: bool) -> (Rig, u64) {
    let pictures = Arc::new(Pictures {
        plain: AtomicBool::new(plain),
        ..Pictures::default()
    });
    let bytes = Arc::new(Bytes::default());
    let memory = MemoryPolicy {
        cache_size: 1 << 20,
        decode_concurrency: 1,
        third_decode_memory: None,
        decode_attempts: 2,
    };
    let mut config = Config::new(memory, pictures.clone());
    config.prefetch_pages = 0;
    let loader = PageLoader::new(Source(Arc::clone(&bytes)), config).unwrap();
    pictures.loader.set(loader.downgrade()).ok().unwrap();
    loader.request(0).unwrap();
    let image = ready(&loader, 0).await;
    let rig = Rig {
        loader,
        pictures,
        bytes,
    };
    (rig, image)
}

async fn rig() -> (Rig, u64) {
    rig_with(false).await
}

impl Rig {
    fn full_decodes(&self) -> usize {
        self.pictures.full.load(Ordering::SeqCst)
    }

    fn script(&self, full: Full) {
        self.pictures.script.lock().unwrap().push(full);
    }

    /// Gates the next full decode: the receiver hears it start, the sender
    /// lets it end.
    fn gate(&self) -> (Receiver<()>, Sender<()>) {
        let (started, starts) = channel();
        let (release, released) = channel();
        self.script(Full::Gate(started, released));
        (starts, release)
    }

    fn call(&self, image: u64) -> JoinHandle<Option<Content>> {
        let loader = self.loader.clone();
        std::thread::spawn(move || loader.sharper(0, image))
    }

    /// Waits until `calls` numbers are taken.
    fn taken(&self, calls: u64) {
        while self.loader.inner.sharper.latest.load(Ordering::SeqCst) < calls {
            std::thread::yield_now();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_full_page_leaves_the_shown_image_and_the_cache_as_they_are() {
    let (rig, image) = rig().await;
    let size = rig.loader.pages()[0].size();
    let bytes = rig.loader.pages()[0].bytes();
    let mut changes = rig.loader.subscribe();
    changes.mark_unchanged();
    let full = rig.loader.sharper(0, image).unwrap();
    assert_eq!((full.width, full.height), (FULL.width, FULL.height));
    assert!(!changes.has_changed().unwrap());
    assert_eq!(rig.loader.pages()[0].size(), size);
    assert_eq!(rig.loader.pages()[0].bytes(), bytes);
    let cached = rig.loader.inner.desk.locked().cached(0).unwrap();
    assert_eq!((cached.id(), cached.users()), (image, 1));
    assert_eq!(ready(&rig.loader, 0).await, image);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_sharper_image_a_held_page_shows_is_decoded() {
    let (rig, image) = rig().await;
    assert!(rig.loader.sharper(0, image + 1).is_none(), "a stale image");
    assert!(rig.loader.sharper(9, image).is_none(), "no such page");
    // Page 1 is decoded ahead of no viewer.
    rig.loader.set_start_page(1);
    let other = ready(&rig.loader, 1).await;
    assert!(rig.loader.sharper(1, other).is_none(), "not held");
    rig.loader.cancel_request(0);
    assert!(rig.loader.sharper(0, image).is_none(), "let go");
    rig.loader.request(0).unwrap();
    assert!(rig.loader.sharper(0, image).is_some());
    // A pinned page keeps showing its image when the loader closes.
    let PageStatus::Ready(shown) = rig.loader.pages()[0].status() else {
        panic!("the page is ready");
    };
    let pin = shown.pin();
    rig.loader.close();
    assert!(rig.loader.sharper(0, image).is_none(), "closed");
    drop(pin);
    assert_eq!(rig.full_decodes(), 1);

    let (rig, image) = rig_with(true).await;
    assert!(rig.loader.sharper(0, image).is_none(), "nothing sharper");
    assert_eq!(rig.full_decodes(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newer_call_ends_the_older_ones() {
    let (rig, image) = rig().await;
    let (starts, release) = rig.gate();
    let running = rig.call(image);
    starts.recv_timeout(PATIENCE).unwrap();
    let waiting = rig.call(image);
    rig.taken(2);
    let newest = rig.call(image);
    rig.taken(3);
    release.send(()).unwrap();
    assert!(running.join().unwrap().is_none());
    assert!(waiting.join().unwrap().is_none());
    assert!(newest.join().unwrap().is_some());
    assert_eq!(rig.full_decodes(), 2, "the waiting call decodes nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn forgetting_ends_the_calls_that_have_not_returned() {
    let (rig, image) = rig().await;
    let (starts, release) = rig.gate();
    let running = rig.call(image);
    starts.recv_timeout(PATIENCE).unwrap();
    let waiting = rig.call(image);
    rig.taken(2);
    rig.loader.forget_sharper();
    release.send(()).unwrap();
    assert!(running.join().unwrap().is_none());
    assert!(waiting.join().unwrap().is_none());
    assert_eq!(rig.full_decodes(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_let_go_while_it_decodes_gets_nothing() {
    let (rig, image) = rig().await;
    let (starts, release) = rig.gate();
    let running = rig.call(image);
    starts.recv_timeout(PATIENCE).unwrap();
    rig.loader.cancel_request(0);
    release.send(()).unwrap();
    assert!(running.join().unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_full_decode_is_not_tried_again_and_changes_nothing() {
    let (rig, image) = rig().await;
    rig.loader.set_start_page(1);
    let idle = ready(&rig.loader, 1).await;
    for failure in [
        Full::Fail(DecodeError::OutOfMemory),
        Full::Panic,
        Full::Size(Size {
            width: 3,
            height: 6,
        }),
    ] {
        rig.script(failure);
        assert!(rig.loader.sharper(0, image).is_none());
    }
    assert_eq!(rig.full_decodes(), 3);
    rig.bytes.gone.store(true, Ordering::SeqCst);
    assert!(rig.loader.sharper(0, image).is_none());
    assert_eq!(rig.full_decodes(), 3);
    assert_eq!(ready(&rig.loader, 0).await, image);
    // Nothing was trimmed to make room.
    let cached = rig.loader.inner.desk.locked().cached(1).unwrap();
    assert_eq!(cached.id(), idle);
    rig.bytes.gone.store(false, Ordering::SeqCst);
    assert!(rig.loader.sharper(0, image).is_some());
}
