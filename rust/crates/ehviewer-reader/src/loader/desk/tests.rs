use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::io;
use std::ops::RangeInclusive;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use ehviewer_image::decode::{Decoder, Error as DecodeError, Rendition};
use ehviewer_image::picture::{Content, Format, Frame, Residency, Size};
use ehviewer_locks::Locked;

use crate::loader::{Config, PageLoader, PageSource};
use crate::memory::MemoryPolicy;
use crate::page::PageStatus;

/// How long an expected event may take: far longer than any test needs.
const PATIENCE: Duration = Duration::from_secs(60);

/// The pixels of the sources the budget of the tests holds three decodes of.
const FITTING: u32 = 10_000;

/// Ten bytes a pixel for three decodes of [`FITTING`] pixels.
const BUDGET: u64 = 300_000;

/// Pages that are all stored, whose bytes name them.
struct Stored;

impl PageSource for Stored {
    fn page_count(&self) -> usize {
        20
    }

    fn title(&self) -> String {
        String::new()
    }

    fn extension(&self, _index: usize) -> Option<String> {
        None
    }

    fn stored(&self, _index: usize) -> bool {
        true
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        Ok(vec![u8::try_from(index).unwrap()])
    }

    fn fetch(&self, _loader: &PageLoader, _index: usize, _force: bool, _original: bool) {}

    fn prefetch(&self, _loader: &PageLoader, _pages: &[usize], _alive: &RangeInclusive<usize>) {}

    fn save(&self, _index: usize, _out: &mut dyn io::Write) -> bool {
        false
    }
}

/// How an attempt to decode ends.
#[derive(Clone, Copy)]
enum Answer {
    /// A page whose source has this many pixels.
    Source(u32),
    Memory,
}

#[derive(Default)]
struct Script {
    answers: HashMap<usize, VecDeque<Answer>>,
    /// Whether every decode ends at once, as the test is over.
    over: bool,
}

/// Decodes that wait until the test says how they end.
#[derive(Default)]
struct Gated {
    script: Mutex<Script>,
    told: Condvar,
}

impl fmt::Debug for Gated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Gated")
    }
}

fn page(pixels: u32) -> Content {
    let size = Size {
        width: 1,
        height: 1,
    };
    Content {
        width: 1,
        height: 1,
        layout: size,
        source: Size {
            width: pixels,
            height: 1,
        },
        format: Format::Png,
        residency: Residency::Software,
        frames: vec![Frame {
            rgba: vec![0; 4],
            duration: Duration::ZERO,
        }],
        playback: None,
        plays: Some(1),
    }
}

impl Decoder for Gated {
    fn decode(&self, source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
        let index = usize::from(source[0]);
        let waiting = |script: &mut Script| {
            !script.over && script.answers.get(&index).is_none_or(VecDeque::is_empty)
        };
        let (mut script, _) = self
            .told
            .wait_timeout_while(self.script.locked(), PATIENCE, waiting)
            .unwrap();
        match script.answers.get_mut(&index).and_then(VecDeque::pop_front) {
            Some(Answer::Memory) => Err(DecodeError::OutOfMemory),
            Some(Answer::Source(pixels)) => Ok(page(pixels)),
            None => Ok(page(FITTING)),
        }
    }
}

struct Rig {
    loader: PageLoader,
    decoder: Arc<Gated>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        // The runtime waits for its blocking threads.
        self.loader.close();
        self.decoder.script.locked().over = true;
        self.decoder.told.notify_all();
    }
}

impl Rig {
    /// A loader showing page 0 with a window of `window` pages ahead.
    fn new(third_decode_memory: Option<u64>, window: u32) -> Self {
        let decoder = Arc::new(Gated::default());
        let memory = MemoryPolicy {
            cache_size: 1 << 20,
            decode_concurrency: 2,
            third_decode_memory,
            decode_attempts: 2,
        };
        let mut config = Config::new(memory, decoder.clone());
        config.prefetch_pages = window;
        let loader = PageLoader::new(Stored, config).unwrap();
        loader.set_start_page(0);
        Self { loader, decoder }
    }

    /// The pages being decoded. A decode takes its slot before the call that
    /// lets it start returns.
    fn running(&self) -> BTreeSet<usize> {
        self.loader
            .inner
            .desk
            .locked()
            .running
            .keys()
            .copied()
            .collect()
    }

    fn hold(&self, index: usize) {
        self.loader.request(index).unwrap();
    }

    /// Ends the decode of `index` with `answer` and starts what may follow.
    async fn end(&self, index: usize, answers: &[Answer]) {
        let mut status = self.loader.pages()[index].subscribe();
        self.decoder
            .script
            .locked()
            .answers
            .entry(index)
            .or_default()
            .extend(answers);
        self.decoder.told.notify_all();
        // The page is told its outcome after the desk gave the slot back.
        tokio::time::timeout(
            PATIENCE,
            status.wait_for(|status| {
                matches!(status, PageStatus::Ready(_) | PageStatus::Failed { .. })
            }),
        )
        .await
        .expect("the decode ends")
        .expect("the loader is alive");
        // The decode's own thread may not have got to this yet.
        self.loader.inner.dispatch();
    }

    async fn decoded(&self, index: usize, pixels: u32) {
        self.end(index, &[Answer::Source(pixels)]).await;
    }

    async fn run_out_of_memory(&self, index: usize) {
        self.end(index, &[Answer::Memory, Answer::Memory]).await;
    }
}

fn pages<const N: usize>(indices: [usize; N]) -> BTreeSet<usize> {
    BTreeSet::from(indices)
}

#[tokio::test]
async fn no_third_decode_starts_before_a_first_one_has_ended() {
    let rig = Rig::new(Some(BUDGET), 6);
    assert_eq!(rig.running(), pages([0, 1]));
    rig.hold(5);
    assert_eq!(rig.running(), pages([0, 1]));
    rig.decoded(0, FITTING).await;
    // The held page first, then a page ahead in the third slot.
    assert_eq!(rig.running(), pages([1, 2, 5]));
}

#[tokio::test]
async fn a_held_page_takes_the_third_slot_beside_two_pages_ahead() {
    let rig = Rig::new(Some(BUDGET), 6);
    rig.decoded(0, FITTING).await;
    assert_eq!(
        rig.running(),
        pages([1, 2]),
        "never three pages nobody holds"
    );
    rig.hold(7);
    assert_eq!(rig.running(), pages([1, 2, 7]));
}

#[tokio::test]
async fn a_page_ahead_takes_the_third_slot_beside_a_held_one() {
    let rig = Rig::new(Some(BUDGET), 6);
    rig.hold(0);
    rig.decoded(1, FITTING).await;
    assert_eq!(rig.running(), pages([0, 2, 3]));
}

#[tokio::test]
async fn the_third_slot_needs_three_decodes_of_the_largest_source_to_fit() {
    for (pixels, third) in [(FITTING - 1, true), (FITTING, true), (FITTING + 1, false)] {
        let rig = Rig::new(Some(BUDGET), 6);
        rig.decoded(0, pixels).await;
        rig.hold(7);
        assert_eq!(rig.running().contains(&7), third, "{pixels} pixels");
        assert_eq!(rig.running().len(), if third { 3 } else { 2 });
    }
}

#[tokio::test]
async fn a_larger_page_later_closes_the_third_slot() {
    let rig = Rig::new(Some(BUDGET), 6);
    rig.decoded(0, FITTING).await;
    rig.decoded(1, FITTING + 1).await;
    assert_eq!(rig.running(), pages([2, 3]));
    // A smaller page does not reopen it.
    rig.decoded(2, 1).await;
    rig.hold(7);
    assert_eq!(rig.running(), pages([3, 4]));
}

#[tokio::test]
async fn without_memory_for_it_no_third_decode_starts_and_a_held_page_is_next() {
    // What a low-RAM device and one of unknown RAM plan.
    for memory in [
        MemoryPolicy::plan(1 << 29, 8 << 30, true).third_decode_memory,
        MemoryPolicy::plan(1 << 29, -1, false).third_decode_memory,
    ] {
        let rig = Rig::new(memory, 6);
        rig.decoded(0, 1).await;
        rig.hold(7);
        assert_eq!(rig.running(), pages([1, 2]));
        rig.decoded(1, 1).await;
        assert_eq!(rig.running(), pages([2, 7]));
    }
}

#[tokio::test]
async fn a_decode_out_of_memory_at_every_attempt_ends_the_third_slot() {
    let rig = Rig::new(Some(BUDGET), 6);
    rig.decoded(0, FITTING).await;
    rig.run_out_of_memory(1).await;
    // The retry gave up the idle image of page 0, which is decoded again.
    assert_eq!(rig.running(), pages([0, 2]));
    rig.hold(7);
    assert_eq!(rig.running(), pages([0, 2]));
    // A restart keeps what is known.
    rig.loader.restart();
    rig.hold(8);
    assert_eq!(rig.running(), pages([0, 2]));
}

#[tokio::test]
async fn a_decode_that_fits_at_its_second_attempt_keeps_the_third_slot() {
    let rig = Rig::new(Some(BUDGET), 6);
    rig.end(0, &[Answer::Memory, Answer::Source(FITTING)]).await;
    rig.hold(7);
    assert_eq!(rig.running(), pages([1, 2, 7]));
}

#[tokio::test]
async fn a_restart_keeps_the_largest_source() {
    let rig = Rig::new(Some(BUDGET), 6);
    rig.decoded(0, FITTING).await;
    rig.loader.restart();
    assert_eq!(rig.running(), pages([1, 2]));
    rig.hold(7);
    assert_eq!(rig.running(), pages([1, 2, 7]));
}
