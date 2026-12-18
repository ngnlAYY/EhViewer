//! The page loader over a scripted source: states, the preload window,
//! cancel rules, the memory policy, retries and closing.

use std::io;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

use ehviewer_domain::reader::ReaderScheduleError;
use ehviewer_reader::decode::{Decoder, Error as DecodeError};
use ehviewer_reader::loader::{Config, Error, PageLoader, PageSource, ReadProgress};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::{Content, Size};
use ehviewer_spider::PageError;

use crate::fixtures::{Answer, Scripted, content};

/// What the loader asked the fake source for.
#[derive(Default)]
struct Log {
    fetched: Vec<(usize, bool, bool)>,
    prefetched: Vec<(Vec<usize>, RangeInclusive<usize>)>,
}

pub struct Fake {
    pages: usize,
    title: String,
    auto_ready: bool,
    log: Mutex<Log>,
    broken: Mutex<Vec<usize>>,
    fail_fetch: AtomicBool,
    closed: AtomicBool,
    entered: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    gate: Mutex<Option<Receiver<()>>>,
}

impl Fake {
    pub fn new(pages: usize) -> Arc<Self> {
        Arc::new(Self {
            pages,
            title: "A/B: C?".to_owned(),
            auto_ready: true,
            log: Mutex::new(Log::default()),
            broken: Mutex::new(Vec::new()),
            fail_fetch: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            entered: Mutex::new(None),
            gate: Mutex::new(None),
        })
    }

    fn fetched(&self) -> Vec<(usize, bool, bool)> {
        self.log.lock().unwrap().fetched.clone()
    }
}

struct Source(Arc<Fake>);

impl PageSource for Source {
    fn page_count(&self) -> usize {
        self.0.pages
    }

    fn title(&self) -> String {
        self.0.title.clone()
    }

    fn extension(&self, index: usize) -> Option<String> {
        index.is_multiple_of(2).then(|| "PNG".to_owned())
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        if let Some(entered) = self.0.entered.lock().unwrap().take() {
            let _ = entered.send(());
        }
        if let Some(gate) = self.0.gate.lock().unwrap().take() {
            gate.recv().unwrap();
        }
        if self.0.broken.lock().unwrap().contains(&index) {
            return Err(io::Error::other("the page file is gone"));
        }
        Ok(vec![u8::try_from(index).unwrap()])
    }

    fn fetch(&self, loader: &PageLoader, index: usize, force: bool, original: bool) {
        self.0
            .log
            .lock()
            .unwrap()
            .fetched
            .push((index, force, original));
        if self.0.fail_fetch.load(Ordering::SeqCst) {
            loader.notify_failed(index, Some(PageError::plain("fetch failed".to_owned())));
        } else if self.0.auto_ready {
            loader.notify_source_ready(index);
        }
    }

    fn prefetch(&self, _loader: &PageLoader, pages: &[usize], alive: &RangeInclusive<usize>) {
        self.0
            .log
            .lock()
            .unwrap()
            .prefetched
            .push((pages.to_vec(), alive.clone()));
    }

    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        out.write_all(&[u8::try_from(index).unwrap()]).is_ok()
    }

    fn close(&self) {
        self.0.closed.store(true, Ordering::SeqCst);
    }
}

fn policy(cache_size: usize) -> MemoryPolicy {
    MemoryPolicy {
        cache_size,
        decode_concurrency: 2,
        decode_attempts: 2,
    }
}

pub fn loader_with(fake: &Arc<Fake>, decoder: Arc<dyn Decoder>, cache_size: usize) -> PageLoader {
    let mut config = Config::new(policy(cache_size), decoder);
    config.prefetch_pages = 2;
    PageLoader::new(Source(Arc::clone(fake)), config).unwrap()
}

fn loader(fake: &Arc<Fake>) -> PageLoader {
    loader_with(fake, Arc::new(Scripted::new(10, Vec::new())), 1000)
}

pub async fn until(
    loader: &PageLoader,
    index: usize,
    done: impl Fn(&PageStatus) -> bool,
) -> PageStatus {
    let mut receiver = loader.pages()[index].subscribe();
    let status = tokio::time::timeout(
        Duration::from_secs(10),
        receiver.wait_for(|status| done(status)),
    )
    .await
    .expect("the page reaches the expected status")
    .expect("the loader is alive");
    status.clone()
}

pub fn is_ready(status: &PageStatus) -> bool {
    matches!(status, PageStatus::Ready(_))
}

fn is_wait(status: &PageStatus) -> bool {
    matches!(status, PageStatus::Wait)
}

fn is_failed(status: &PageStatus) -> bool {
    matches!(status, PageStatus::Failed(_))
}

fn failure(status: &PageStatus) -> Option<String> {
    match status {
        PageStatus::Failed(error) => error.as_ref().map(|error| error.text().to_owned()),
        other => panic!("not failed: {other:?}"),
    }
}

pub fn ready_image(status: &PageStatus) -> Arc<ehviewer_reader::picture::Image> {
    match status {
        PageStatus::Ready(image) => Arc::clone(image),
        other => panic!("not ready: {other:?}"),
    }
}

#[tokio::test]
async fn a_request_fetches_decodes_and_publishes_the_page() {
    let fake = Fake::new(10);
    let loader = loader(&fake);
    assert_eq!(loader.size(), 10);
    assert!(matches!(loader.pages()[0].status(), PageStatus::Wait));
    assert_eq!(loader.pages()[3].index(), 3);
    loader.request(0).unwrap();
    let status = until(&loader, 0, is_ready).await;
    assert_eq!(ready_image(&status).allocation_size(), 10);
    assert_eq!(fake.fetched(), [(0, false, false)]);
    let log = fake.log.lock().unwrap();
    assert_eq!(log.prefetched, [(vec![1, 2], 0..=7)]);
}

#[tokio::test]
async fn the_preload_window_follows_the_direction_of_reading() {
    let fake = Fake::new(20);
    let loader = loader(&fake);
    loader.request(10).unwrap();
    loader.request(8).unwrap();
    loader.request(8).unwrap();
    let log = fake.log.lock().unwrap();
    assert_eq!(log.prefetched[0], (vec![11, 12], 6..=17));
    // Going back preloads the pages before, nearest first, with the window
    // clamped at the first page.
    assert_eq!(log.prefetched[1], (vec![7, 6], 1..=12));
    drop(log);
    loader.request(1).unwrap();
    let log = fake.log.lock().unwrap();
    assert_eq!(log.prefetched[3], (vec![0], 0..=5));
}

#[tokio::test]
async fn the_window_does_not_preload_pages_that_are_loading_or_ready() {
    let fake = Fake::new(10);
    let loader = loader(&fake);
    loader.request(0).unwrap();
    until(&loader, 0, is_ready).await;
    loader.notify_percent(1, 0.5);
    loader.request(0).unwrap();
    loader.notify_source_ready(2);
    until(&loader, 2, is_ready).await;
    loader.request(0).unwrap();
    let log = fake.log.lock().unwrap();
    assert_eq!(log.prefetched[0].0, [1, 2]);
    assert_eq!(log.prefetched[1].0, [2]);
    assert_eq!(log.prefetched[2].0, Vec::<usize>::new());
}

#[tokio::test]
async fn a_ready_page_is_served_from_the_cache_without_fetching_again() {
    let fake = Fake::new(10);
    let loader = loader(&fake);
    loader.request(0).unwrap();
    let first = ready_image(&until(&loader, 0, is_ready).await);
    loader.request(1).unwrap();
    until(&loader, 1, is_ready).await;
    loader.request(0).unwrap();
    let again = ready_image(&loader.pages()[0].status());
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(fake.fetched(), [(0, false, false), (1, false, false)]);
}

#[tokio::test]
async fn download_progress_sets_the_loading_state() {
    let fake = Fake::new(3);
    let loader = loader(&fake);
    loader.notify_percent(1, 0.25);
    assert!(
        matches!(loader.pages()[1].status(), PageStatus::Loading { progress } if (progress - 0.25).abs() < f32::EPSILON)
    );
    let mut receiver = loader.pages()[1].subscribe();
    loader.notify_percent(1, 0.5);
    assert!(
        matches!(*receiver.borrow_and_update(), PageStatus::Loading { progress } if (progress - 0.5).abs() < f32::EPSILON)
    );
    loader.notify_failed(1, Some(PageError::plain("down".to_owned())));
    assert_eq!(
        failure(&loader.pages()[1].status()).as_deref(),
        Some("down")
    );
    loader.notify_percent(1, 0.1);
    assert!(matches!(
        loader.pages()[1].status(),
        PageStatus::Loading { .. }
    ));
    // Pages outside the loader are ignored.
    loader.notify_percent(9, 0.5);
    loader.notify_failed(9, None);
    loader.notify_source_ready(9);
    loader.cancel_request(9);
}

#[tokio::test]
async fn a_loading_page_publishes_its_progress_in_steps() {
    let fake = Fake::new(1);
    let loader = loader(&fake);
    let page = &loader.pages()[0];
    let mut receiver = page.subscribe();
    let progress = |status: &PageStatus| match status {
        PageStatus::Loading { progress } => *progress,
        other => panic!("the page is loading: {other:?}"),
    };
    // The first fraction starts the loading state.
    loader.notify_percent(0, 0.0);
    assert!(receiver.has_changed().unwrap());
    assert!(progress(&receiver.borrow_and_update()).abs() < f32::EPSILON);
    // Chunks within a step change nothing.
    for fraction in [0.01, 0.02, 0.04] {
        loader.notify_percent(0, fraction);
    }
    assert!(!receiver.has_changed().unwrap());
    assert!(progress(&page.status()).abs() < f32::EPSILON);
    // A step is published.
    loader.notify_percent(0, 0.06);
    assert!(receiver.has_changed().unwrap());
    assert!((progress(&receiver.borrow_and_update()) - 0.06).abs() < f32::EPSILON);
    // The end is published once, however near the last step.
    loader.notify_percent(0, 0.99);
    receiver.borrow_and_update();
    loader.notify_percent(0, 1.0);
    assert!(receiver.has_changed().unwrap());
    assert!((progress(&receiver.borrow_and_update()) - 1.0).abs() < f32::EPSILON);
    loader.notify_percent(0, 1.0);
    assert!(!receiver.has_changed().unwrap());
    // A download that starts again is published.
    loader.notify_percent(0, 0.0);
    assert!(receiver.has_changed().unwrap());
}

#[tokio::test]
async fn failures_carry_the_message_the_reader_shows() {
    let fake = Fake::new(4);
    let decoder = Arc::new(Scripted::new(10, vec![Answer::Corrupt]));
    let loader = loader_with(&fake, decoder, 1000);
    loader.request(0).unwrap();
    let message = failure(&until(&loader, 0, is_failed).await);
    assert_eq!(
        message.as_deref(),
        Some("the image cannot be decoded: scripted")
    );
    fake.broken.lock().unwrap().push(1);
    loader.request(1).unwrap();
    let message = failure(&until(&loader, 1, is_failed).await);
    assert_eq!(message.as_deref(), Some("the page file is gone"));
    fake.fail_fetch.store(true, Ordering::SeqCst);
    loader.request(2).unwrap();
    assert_eq!(
        failure(&loader.pages()[2].status()).as_deref(),
        Some("fetch failed")
    );
}

#[tokio::test]
async fn a_panicking_decoder_fails_the_page() {
    let fake = Fake::new(2);
    let decoder = Arc::new(Scripted::new(10, vec![Answer::Panic]));
    let loader = loader_with(&fake, decoder, 1000);
    loader.request(0).unwrap();
    let message = failure(&until(&loader, 0, is_failed).await);
    assert_eq!(message.as_deref(), Some("the decoder stopped unexpectedly"));
}

#[tokio::test]
async fn retry_fetches_again_with_force_and_the_original_flag() {
    let fake = Fake::new(4);
    let decoder = Arc::new(Scripted::new(10, vec![Answer::Corrupt]));
    let loader = loader_with(&fake, decoder, 1000);
    loader.request(0).unwrap();
    until(&loader, 0, is_failed).await;
    loader.retry_page(0, true).unwrap();
    until(&loader, 0, is_ready).await;
    assert_eq!(fake.fetched(), [(0, false, false), (0, true, true)]);
    let first = ready_image(&loader.pages()[0].status());
    loader.retry_page(0, false).unwrap();
    let second = ready_image(
        &until(
            &loader,
            0,
            |status| matches!(status, PageStatus::Ready(image) if !Arc::ptr_eq(image, &first)),
        )
        .await,
    );
    assert_eq!(first.users(), 0, "the replaced image was released");
    assert!(second.users() >= 1);
    assert_eq!(fake.fetched()[2], (0, true, false));
}

#[tokio::test]
async fn restart_resets_every_page_and_releases_the_cache() {
    let fake = Fake::new(4);
    let loader = loader(&fake);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    loader.notify_failed(3, None);
    loader.restart();
    assert!(loader.pages().iter().all(|page| is_wait(&page.status())));
    assert_eq!(image.users(), 0);
    assert!(image.content().is_none());
}

#[tokio::test]
async fn a_page_keeps_the_size_of_its_last_image_while_it_waits() {
    let fake = Fake::new(3);
    let loader = loader(&fake);
    assert_eq!(loader.pages()[0].size(), None);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    let size = Size {
        width: 1,
        height: 1,
    };
    assert_eq!(image.size(), size);
    assert_eq!(loader.pages()[0].size(), Some(size));
    loader.restart();
    assert!(is_wait(&loader.pages()[0].status()));
    assert_eq!(loader.pages()[0].size(), Some(size));
    assert_eq!(loader.pages()[1].size(), None);
}

#[tokio::test]
async fn a_request_for_a_page_a_viewer_holds_keeps_its_image() {
    let fake = Fake::new(4);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 20);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    let pin = image.pin().expect("the cache holds the image");
    for index in 1..=2 {
        loader.request(index).unwrap();
        until(&loader, index, is_ready).await;
    }
    // The cache holds two pages: page 0 left it and lives on through its pin.
    assert_eq!(image.users(), 1);
    loader.request(0).unwrap();
    assert!(matches!(
        loader.pages()[0].status(),
        PageStatus::Ready(shown) if Arc::ptr_eq(&shown, &image)
    ));
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 3);
    assert_eq!(fake.fetched().len(), 3);
    loader.release_pin(0, pin);
    assert!(is_wait(&loader.pages()[0].status()));
}

#[derive(Debug, Default)]
struct Switched(Mutex<Vec<bool>>);

impl Decoder for Switched {
    fn decode(&self, _source: Vec<u8>) -> Result<Content, DecodeError> {
        Ok(content(10))
    }

    fn set_crop_border(&self, crop: bool) {
        self.0.lock().unwrap().push(crop);
    }
}

#[tokio::test]
async fn the_crop_switch_reaches_the_decoder_and_decodes_every_page_again() {
    let fake = Fake::new(3);
    let decoder = Arc::new(Switched::default());
    let loader = loader_with(&fake, decoder.clone(), 1000);
    loader.request(0).unwrap();
    until(&loader, 0, is_ready).await;
    loader.set_crop_border(true);
    assert_eq!(*decoder.0.lock().unwrap(), [true]);
    assert!(is_wait(&loader.pages()[0].status()));
    loader.request(0).unwrap();
    until(&loader, 0, is_ready).await;
}

#[tokio::test]
async fn requests_outside_the_pages_are_rejected() {
    let fake = Fake::new(3);
    let loader = loader(&fake);
    assert!(matches!(
        loader.request(3),
        Err(ReaderScheduleError::PageIndexOutOfBounds {
            index: 3,
            page_count: 3
        })
    ));
    assert!(loader.retry_page(7, false).is_err());
    assert!(loader.request(usize::MAX).is_err());
}

fn gated(fake: &Arc<Fake>) -> (tokio::sync::oneshot::Receiver<()>, Sender<()>) {
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    let (sender, receiver) = channel();
    *fake.entered.lock().unwrap() = Some(entered_tx);
    *fake.gate.lock().unwrap() = Some(receiver);
    (entered_rx, sender)
}

#[tokio::test]
async fn cancelling_a_running_request_fails_the_page_without_a_message() {
    let fake = Fake::new(3);
    let loader = loader(&fake);
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    loader.cancel_request(0);
    assert_eq!(failure(&loader.pages()[0].status()), None);
    // The decode that already started finishes and publishes the page.
    release.send(()).unwrap();
    until(&loader, 0, is_ready).await;
    // A finished job is left alone, and so is a page without a job.
    loader.cancel_request(0);
    loader.cancel_request(1);
    assert!(is_ready(&loader.pages()[0].status()));
    assert!(is_wait(&loader.pages()[1].status()));
}

#[tokio::test]
async fn a_second_source_ready_while_a_job_runs_starts_no_second_job() {
    let fake = Fake::new(2);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    let (entered, release) = gated(&fake);
    loader.notify_source_ready(0);
    entered.await.unwrap();
    loader.notify_source_ready(0);
    release.send(()).unwrap();
    until(&loader, 0, is_ready).await;
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn the_cache_evicts_the_oldest_page_and_the_page_waits_again() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(40, Vec::new()));
    let loader = loader_with(&fake, decoder, 100);
    let mut images = Vec::new();
    for index in 0..3 {
        loader.request(index).unwrap();
        images.push(ready_image(&until(&loader, index, is_ready).await));
    }
    until(&loader, 0, is_wait).await;
    assert_eq!(images[0].users(), 0);
    assert!(images[0].content().is_none());
    assert!(is_ready(&loader.pages()[1].status()));
    assert!(is_ready(&loader.pages()[2].status()));
}

#[tokio::test]
async fn a_page_the_reader_holds_stays_ready_when_the_cache_evicts_it() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(40, Vec::new()));
    let loader = loader_with(&fake, decoder, 100);
    loader.request(0).unwrap();
    let held = ready_image(&until(&loader, 0, is_ready).await);
    let pin = held.pin().unwrap();
    for index in 1..3 {
        loader.request(index).unwrap();
        until(&loader, index, is_ready).await;
    }
    assert!(is_ready(&loader.pages()[0].status()));
    assert_eq!(held.users(), 1);
    assert!(held.content().is_some());
    drop(pin);
    assert!(held.content().is_none());
}

#[tokio::test]
async fn releasing_the_last_user_of_an_evicted_page_makes_it_wait_again() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(40, Vec::new()));
    let loader = loader_with(&fake, decoder, 100);
    loader.request(0).unwrap();
    let held = ready_image(&until(&loader, 0, is_ready).await);
    let pin = held.pin().unwrap();
    for index in 1..3 {
        loader.request(index).unwrap();
        until(&loader, index, is_ready).await;
    }
    assert!(is_ready(&loader.pages()[0].status()));
    loader.release_pin(0, pin);
    assert!(is_wait(&loader.pages()[0].status()));
    assert!(held.content().is_none());
}

#[tokio::test]
async fn releasing_a_pin_that_leaves_other_users_changes_nothing() {
    let fake = Fake::new(6);
    let loader = loader(&fake);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    let pin = image.pin().unwrap();
    loader.release_pin(0, pin);
    assert!(is_ready(&loader.pages()[0].status()));
    assert_eq!(image.users(), 1);
    let stale = image.pin().unwrap();
    loader.retry_page(0, false).unwrap();
    let current = ready_image(&until(&loader, 0, is_ready).await);
    loader.release_pin(0, stale);
    assert!(is_ready(&loader.pages()[0].status()));
    loader.release_pin(99, current.pin().unwrap());
    assert!(is_ready(&loader.pages()[0].status()));
}

#[tokio::test]
async fn one_oversized_page_displaces_the_others_and_stays() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(
        40,
        vec![Answer::Pixels(40), Answer::Pixels(40), Answer::Pixels(5000)],
    ));
    let loader = loader_with(&fake, decoder, 100);
    for index in 0..3 {
        loader.request(index).unwrap();
        until(&loader, index, is_ready).await;
    }
    until(&loader, 0, is_wait).await;
    until(&loader, 1, is_wait).await;
    let big = ready_image(&loader.pages()[2].status());
    assert_eq!(big.users(), 1);
    assert!(big.content().is_some());
}

#[tokio::test]
async fn a_memory_failure_trims_idle_pages_and_decodes_again() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(
        10,
        vec![Answer::Pixels(10), Answer::Pixels(10), Answer::Memory],
    ));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    loader.request(0).unwrap();
    let held = ready_image(&until(&loader, 0, is_ready).await);
    let _pin = held.pin().unwrap();
    loader.request(1).unwrap();
    let idle = ready_image(&until(&loader, 1, is_ready).await);
    loader.request(2).unwrap();
    until(&loader, 2, is_ready).await;
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 4);
    until(&loader, 1, is_wait).await;
    assert!(idle.content().is_none());
    assert!(
        is_ready(&loader.pages()[0].status()),
        "the pinned page is kept"
    );
}

#[tokio::test]
async fn a_second_memory_failure_fails_the_page() {
    let fake = Fake::new(3);
    let decoder = Arc::new(Scripted::new(10, vec![Answer::Memory, Answer::Memory]));
    let loader = loader_with(&fake, decoder, 1000);
    loader.request(0).unwrap();
    let message = failure(&until(&loader, 0, is_failed).await);
    assert_eq!(
        message.as_deref(),
        Some("not enough memory to decode the image")
    );
}

struct Counting {
    now: AtomicUsize,
    peak: AtomicUsize,
    barrier: Barrier,
}

impl std::fmt::Debug for Counting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Counting")
    }
}

impl Decoder for Counting {
    fn decode(&self, _source: Vec<u8>) -> Result<Content, DecodeError> {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        self.barrier.wait();
        self.now.fetch_sub(1, Ordering::SeqCst);
        Ok(content(10))
    }
}

#[tokio::test]
async fn decodes_run_at_most_as_wide_as_the_policy_allows() {
    let fake = Fake::new(6);
    let counting = Arc::new(Counting {
        now: AtomicUsize::new(0),
        peak: AtomicUsize::new(0),
        barrier: Barrier::new(2),
    });
    let loader = loader_with(&fake, counting.clone(), 1000);
    for index in 0..4 {
        loader.notify_source_ready(index);
    }
    for index in 0..4 {
        until(&loader, index, is_ready).await;
    }
    assert_eq!(counting.peak.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn closing_reports_the_progress_once_and_releases_everything() {
    let fake = Fake::new(8);
    let mut config = Config::new(policy(1000), Arc::new(Scripted::new(10, Vec::new())));
    config.gallery_id = Some(77);
    config.start_page = 99;
    let loader = PageLoader::new(Source(Arc::clone(&fake)), config).unwrap();
    assert_eq!(loader.start_page(), 7);
    loader.set_start_page(3);
    loader.request(3).unwrap();
    let image = ready_image(&until(&loader, 3, is_ready).await);
    assert_eq!(
        loader.close(),
        Some(ReadProgress {
            gallery_id: 77,
            page: 3
        })
    );
    assert_eq!(loader.close(), None);
    assert!(fake.closed.load(Ordering::SeqCst));
    assert_eq!(image.users(), 0);
    loader.set_start_page(100);
    assert_eq!(loader.start_page(), 7);

    let anonymous = loader_with(&Fake::new(2), Arc::new(Scripted::new(10, Vec::new())), 100);
    assert_eq!(anonymous.close(), None);
}

#[tokio::test]
async fn a_loader_needs_pages_within_the_supported_count() {
    let config = || Config::new(policy(10), Arc::new(Scripted::new(1, Vec::new())));
    assert!(matches!(
        PageLoader::new(Source(Fake::new(0)), config()),
        Err(Error::NoPages)
    ));
    let error = PageLoader::new(Source(Fake::new(100_001)), config())
        .err()
        .unwrap();
    assert_eq!(error, Error::TooManyPages(100_001));
    assert_eq!(Error::NoPages.to_string(), "the gallery has no pages");
}

#[tokio::test]
async fn file_names_combine_the_title_the_page_number_and_the_extension() {
    let fake = Fake::new(4);
    let loader = loader(&fake);
    assert_eq!(loader.title(), "A/B: C?");
    let name = loader.image_filename(2).unwrap();
    assert!(name.ends_with(" - 3.png"), "{name}");
    assert!(!name.contains(['/', ':', '?']), "{name}");
    assert_eq!(loader.image_filename(1), None);
    let mut saved = Vec::new();
    assert!(loader.save(2, &mut saved));
    assert_eq!(saved, [2]);
    assert!(!loader.save(9, &mut saved));
}

#[tokio::test]
async fn a_weak_handle_does_not_keep_the_loader_alive() {
    let fake = Fake::new(2);
    let loader = loader(&fake);
    let weak = loader.downgrade();
    assert!(weak.clone().upgrade().is_some());
    drop(loader);
    assert!(weak.upgrade().is_none());
}

/// Pages that show an image whose pixels were freed, found after the loader
/// went quiet.
fn dead_pages(loader: &PageLoader) -> Vec<usize> {
    (0..loader.size())
        .filter(|&index| match loader.pages()[index].status() {
            PageStatus::Ready(image) => image.content().is_none(),
            _ => false,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_ready_page_always_has_its_pixels_while_the_reader_pages_back_and_forth() {
    let fake = Fake::new(24);
    // Three pages fit in the cache while five are preloaded by two decoders.
    let loader = loader_with(&fake, Arc::new(Scripted::new(40, Vec::new())), 130);
    let mut pins = std::collections::HashMap::new();
    for round in 0..40 {
        for index in (0..24).chain((0..24).rev()) {
            loader.request(index).unwrap();
            if let PageStatus::Ready(image) = loader.pages()[index].status()
                && let Some(pin) = image.pin()
                && let Some(old) = pins.insert(index, pin)
            {
                loader.release_pin(index, old);
            }
            if index % 3 == 0 {
                for gone in [index.saturating_sub(2), index.saturating_sub(1)] {
                    if let Some(pin) = pins.remove(&gone) {
                        loader.release_pin(gone, pin);
                    }
                }
            }
        }
        for (index, pin) in pins.drain() {
            loader.release_pin(index, pin);
        }
        while let Some(index) = dead_pages(&loader).into_iter().next() {
            let mut receiver = loader.pages()[index].subscribe();
            let settled = tokio::time::timeout(
                Duration::from_secs(5),
                receiver.wait_for(|status| {
                    !matches!(status, PageStatus::Ready(image) if image.content().is_none())
                }),
            )
            .await;
            assert!(settled.is_ok(), "round {round}: page {index} stayed dead");
        }
    }
}

#[tokio::test]
async fn an_in_flight_decode_finishing_after_close_does_not_leak_into_page_cache() {
    struct SignalDecoder {
        done: Arc<tokio::sync::Notify>,
    }
    impl std::fmt::Debug for SignalDecoder {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("SignalDecoder")
        }
    }
    impl Decoder for SignalDecoder {
        fn decode(&self, _source: Vec<u8>) -> Result<Content, DecodeError> {
            self.done.notify_one();
            Ok(content(10))
        }
    }

    let fake = Fake::new(2);
    let done = Arc::new(tokio::sync::Notify::new());
    let loader = loader_with(
        &fake,
        Arc::new(SignalDecoder {
            done: Arc::clone(&done),
        }),
        1000,
    );
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    assert_eq!(loader.close(), None);
    release.send(()).unwrap();
    done.notified().await;
    tokio::task::yield_now().await;
    assert!(is_wait(&loader.pages()[0].status()));
    assert_eq!(dead_pages(&loader), Vec::<usize>::new());
}

#[tokio::test]
async fn releasing_last_pin_or_reset_released_returns_evicted_page_to_waiting() {
    let fake = Fake::new(2);
    let loader = loader_with(&fake, Arc::new(Scripted::new(60, Vec::new())), 60);
    loader.request(0).unwrap();
    let image0 = ready_image(&until(&loader, 0, is_ready).await);
    let pin0 = image0.pin().expect("pinned");

    // Evict page 0 from cache while pin0 still holds it alive, then release_pin resets page 0.
    loader.request(1).unwrap();
    let _image1 = ready_image(&until(&loader, 1, is_ready).await);
    loader.release_pin(0, pin0);
    assert!(is_wait(&loader.pages()[0].status()));

    // Request again while another pin keeps users() > 0, then test reset_released after unpin.
    loader.request(0).unwrap();
    let image0_again = ready_image(&until(&loader, 0, is_ready).await);
    let held_pin = image0_again.pin().unwrap();
    loader.reset_released(0, &image0_again);
    assert!(is_ready(&loader.pages()[0].status()));
    drop(held_pin);

    let fake2 = Fake::new(1);
    let loader2 = loader_with(&fake2, Arc::new(Scripted::new(10, Vec::new())), 10);
    loader2.request(0).unwrap();
    let img = ready_image(&until(&loader2, 0, is_ready).await);
    let pin2 = img.pin().unwrap();
    loader2.close();
    assert!(pin2.release());
    loader2.reset_released(0, &img);
    assert!(is_wait(&loader2.pages()[0].status()));
}
