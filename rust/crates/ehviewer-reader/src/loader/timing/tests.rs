use std::collections::BTreeSet;
use std::io;
use std::ops::RangeInclusive;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use ehviewer_image::decode::{Decoder, Error as DecodeError, Rendition};
use ehviewer_image::picture::{Frame, Residency};
use ehviewer_locks::Locked;

use super::*;
use crate::loader::{Config, PageLoader, PageSource};
use crate::memory::MemoryPolicy;
use crate::page::PageStatus;

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

#[test]
fn a_wait_is_told_stage_by_stage() {
    let start = Instant::now();
    let mut waits = Waits::default();
    waits.ask(4, start);
    waits.show(4, after(start, 100));
    waits.arrive(4, after(start, 300));
    waits.arrive(4, after(start, 350));
    waits.store(4, after(start, 700));
    waits.store(4, after(start, 750));
    waits.decode(4, after(start, 720));
    // The viewer asks again while the page decodes.
    waits.ask(4, after(start, 730));
    waits.join(4, after(start, 730));
    let waited = waits.end(4, End::Image, after(start, 900)).unwrap();
    assert_eq!(
        waited.to_string(),
        "page 4 got its image after 900 ms, 800 ms of them as the current page: 300 ms until \
         its bytes came, 400 ms for the rest of them, 20 ms for a decoder, 180 ms decoding"
    );
    assert_eq!(waits.end(4, End::Image, after(start, 950)), None);
}

#[test]
fn a_decode_started_anew_is_the_one_waited_for() {
    let start = Instant::now();
    let mut waits = Waits::default();
    waits.ask(0, start);
    waits.store(0, start);
    waits.decode(0, after(start, 10));
    waits.decode(0, after(start, 40));
    let waited = waits.end(0, End::Image, after(start, 100)).unwrap();
    assert_eq!(waited.stages.map(|stage| stage.as_millis()), [0, 0, 40, 60]);
}

#[test]
fn a_stage_nobody_heard_of_takes_no_time() {
    let start = Instant::now();
    let mut waits = Waits::default();
    waits.ask(0, start);
    let left = waits.end(0, End::Left, after(start, 50)).unwrap();
    assert_eq!(
        left.to_string(),
        "page 0 was left without its image after 50 ms, 0 ms of them as the current page: 50 ms \
         until its bytes came, 0 ms for the rest of them, 0 ms for a decoder, 0 ms decoding"
    );
    waits.ask(1, start);
    waits.decode(1, after(start, 10));
    let waited = waits.end(1, End::Image, after(start, 30)).unwrap();
    assert_eq!(
        waited.stages.map(|stage| stage.as_millis()),
        [10, 0, 0, 20],
        "a decode starts with the bytes there"
    );
    waits.ask(2, start);
    waits.store(2, after(start, 5));
    waits.arrive(2, after(start, 9));
    let waited = waits.end(2, End::Image, after(start, 30)).unwrap();
    assert_eq!(
        waited.stages.iter().sum::<Duration>(),
        waited.total,
        "the stages are the whole wait"
    );
}

#[test]
fn only_the_time_as_the_current_page_counts_as_such() {
    let start = Instant::now();
    let mut waits = Waits::default();
    waits.ask(1, start);
    waits.ask(2, start);
    waits.show(1, after(start, 10));
    waits.show(1, after(start, 20));
    waits.show(2, after(start, 40));
    waits.show(1, after(start, 100));
    let first = waits.end(1, End::Image, after(start, 105)).unwrap();
    let second = waits.end(2, End::Image, after(start, 200)).unwrap();
    assert_eq!(first.current, Duration::from_millis(35));
    assert_eq!(second.current, Duration::from_millis(60));
}

#[test]
fn a_failure_and_the_end_of_the_viewer_end_waits_too() {
    let start = Instant::now();
    let mut waits = Waits::default();
    for index in 0..3 {
        waits.ask(index, start);
    }
    let failed = waits.end(1, End::Failure, after(start, 7)).unwrap();
    assert!(failed.to_string().starts_with("page 1 failed after 7 ms, "));
    let mut left = waits.leave_all(after(start, 9));
    left.sort_by_key(|waited| waited.index);
    let left: Vec<_> = left
        .iter()
        .map(|waited| (waited.index, waited.end))
        .collect();
    assert_eq!(left, [(0, End::Left), (2, End::Left)]);
    assert!(waits.0.is_empty());
}

#[test]
fn a_decode_is_told_with_its_sizes_and_times() {
    let decoded = Decoded::new(
        7,
        &picture(),
        Effort {
            bytes: 1234,
            reading: Duration::from_millis(3),
            decoding: Duration::from_millis(45),
            uploading: Duration::from_millis(6),
        },
    );
    assert_eq!(
        decoded.to_string(),
        "page 7 is a Png of 1234 bytes, 4x6 decoded to 2x3: 3 ms reading, 45 ms decoding, 6 ms \
         uploading"
    );
}

fn picture() -> Content {
    let size = |width, height| Size { width, height };
    Content {
        width: 2,
        height: 3,
        layout: size(4, 6),
        source: size(4, 6),
        format: Format::Png,
        residency: Residency::Software,
        frames: vec![Frame {
            rgba: vec![0; 24],
            duration: Duration::ZERO,
        }],
        playback: None,
        plays: Some(1),
    }
}

/// Stores the pages the test says; a fetch only asks for one.
struct Source(Arc<Mutex<BTreeSet<usize>>>);

impl PageSource for Source {
    fn page_count(&self) -> usize {
        4
    }

    fn title(&self) -> String {
        String::new()
    }

    fn extension(&self, _index: usize) -> Option<String> {
        None
    }

    fn stored(&self, index: usize) -> bool {
        self.0.locked().contains(&index)
    }

    fn open(&self, _index: usize) -> io::Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn fetch(&self, _loader: &PageLoader, _index: usize, _force: bool, _original: bool) {}

    fn prefetch(&self, _loader: &PageLoader, _pages: &[usize], _alive: &RangeInclusive<usize>) {}

    fn save(&self, _index: usize, _out: &mut dyn io::Write) -> bool {
        false
    }
}

/// Ends each decode with what the test sends.
#[derive(Debug)]
struct Gated(Mutex<Receiver<Result<Content, DecodeError>>>);

impl Decoder for Gated {
    fn decode(&self, _source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
        self.0.locked().recv().expect("the test ends every decode")
    }
}

struct Rig {
    loader: PageLoader,
    stored: Arc<Mutex<BTreeSet<usize>>>,
    end: Sender<Result<Content, DecodeError>>,
}

/// What is known of a wait: its bytes arrive, are stored, are decoded, and the
/// page is the current one.
type Known = (bool, bool, bool, bool);

impl Rig {
    fn new() -> Self {
        let stored = Arc::new(Mutex::default());
        let (end, ends) = channel();
        let memory = MemoryPolicy {
            cache_size: 1 << 20,
            decode_concurrency: 1,
            third_decode_memory: None,
            decode_attempts: 1,
        };
        let mut config = Config::new(memory, Arc::new(Gated(Mutex::new(ends))));
        config.prefetch_pages = 1;
        let loader = PageLoader::new(Source(Arc::clone(&stored)), config).unwrap();
        loader.set_start_page(0);
        Self {
            loader,
            stored,
            end,
        }
    }

    fn store(&self, index: usize) {
        self.stored.locked().insert(index);
        self.loader.notify_source_ready(index);
    }

    fn known(&self, index: usize) -> Option<Known> {
        // A decode publishes its page and ends the wait under the desk's lock.
        let _desk = self.loader.inner.desk.locked();
        let waits = self.loader.inner.waits.locked();
        waits.0.get(&index).map(|wait| {
            (
                wait.arriving.is_some(),
                wait.stored.is_some(),
                wait.decoding.is_some(),
                wait.current_since.is_some(),
            )
        })
    }

    async fn ends(&self, index: usize, outcome: Result<Content, DecodeError>) {
        self.end.send(outcome).unwrap();
        let mut status = self.loader.pages()[index].subscribe();
        let ended =
            |status: &PageStatus| matches!(status, PageStatus::Ready(_) | PageStatus::Failed(_));
        tokio::time::timeout(Duration::from_secs(60), status.wait_for(ended))
            .await
            .expect("the decode ends in time")
            .expect("the loader is alive");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_waits_from_its_request_to_its_image() {
    let rig = Rig::new();
    rig.loader.request(0).unwrap();
    assert_eq!(rig.known(0), Some((false, false, false, true)));
    rig.loader.notify_arrival(0);
    assert_eq!(rig.known(0), Some((true, false, false, true)));
    rig.store(0);
    assert_eq!(rig.known(0), Some((true, true, true, true)));
    rig.ends(0, Ok(picture())).await;
    assert_eq!(rig.known(0), None);
    rig.loader.request(0).unwrap();
    assert_eq!(rig.known(0), None, "the cache answers");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wait_ends_when_the_viewer_leaves_or_the_page_fails() {
    let rig = Rig::new();
    rig.loader.request(2).unwrap();
    assert_eq!(rig.known(2), Some((false, false, false, false)));
    rig.loader.set_start_page(2);
    assert_eq!(rig.known(2), Some((false, false, false, true)));
    rig.loader.set_start_page(1);
    assert_eq!(rig.known(2), Some((false, false, false, false)));
    rig.loader.cancel_request(2);
    assert_eq!(rig.known(2), None);
    rig.loader.request(2).unwrap();
    rig.loader.notify_failed(2, None);
    assert_eq!(rig.known(2), None);
    rig.loader.request(2).unwrap();
    rig.store(2);
    assert_eq!(rig.known(2), Some((false, true, true, false)));
    rig.ends(2, Err(DecodeError::OutOfMemory)).await;
    assert_eq!(rig.known(2), None);
    rig.loader.request(3).unwrap();
    rig.loader.close();
    assert_eq!(rig.known(3), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_asked_for_while_it_decodes_waits_for_that_decode_alone() {
    let rig = Rig::new();
    rig.store(1);
    assert_eq!(rig.known(1), None, "decoded ahead of its viewer");
    rig.loader.request(1).unwrap();
    assert_eq!(rig.known(1), Some((false, true, true, false)));
    // Its bytes are fetched again, so the decode that runs is not waited for.
    rig.loader.retry_page(1, false).unwrap();
    assert_eq!(rig.known(1), Some((false, false, false, false)));
    rig.end.send(Ok(picture())).unwrap();
}
