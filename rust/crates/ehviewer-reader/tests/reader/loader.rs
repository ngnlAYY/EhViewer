//! The page loader over a scripted source: states, the preload window, held
//! pages, the memory policy, retries and closing.

use std::collections::BTreeSet;
use std::io;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

use ehviewer_domain::reader::ReaderScheduleError;
use ehviewer_reader::decode::{Decoder, Error as DecodeError, Rendition};
use ehviewer_reader::loader::{Config, Error, PageLoader, PageSource, ReadProgress};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::{Content, Renderer, Size};
use ehviewer_spider::PageError;

use crate::fixtures::{Answer, Scripted, content};

#[derive(Default)]
struct Log {
    fetched: Vec<(usize, bool, bool)>,
    prefetched: Vec<(Vec<usize>, RangeInclusive<usize>)>,
    shown: Vec<usize>,
}

pub struct Fake {
    pages: usize,
    title: String,
    /// A fetch stores its page here unless `fail_fetch` is set.
    stored: Mutex<BTreeSet<usize>>,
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
            stored: Mutex::new(BTreeSet::new()),
            log: Mutex::new(Log::default()),
            broken: Mutex::new(Vec::new()),
            fail_fetch: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            entered: Mutex::new(None),
            gate: Mutex::new(None),
        })
    }

    pub fn stored(pages: usize) -> Arc<Self> {
        let fake = Self::new(pages);
        fake.stored.lock().unwrap().extend(0..pages);
        fake
    }

    pub fn store(&self, loader: &PageLoader, index: usize) {
        self.stored.lock().unwrap().insert(index);
        loader.notify_source_ready(index);
    }

    fn fetched(&self) -> Vec<(usize, bool, bool)> {
        self.log.lock().unwrap().fetched.clone()
    }

    pub fn fetched_count(&self) -> usize {
        self.fetched().len()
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

    fn stored(&self, index: usize) -> bool {
        self.0.stored.lock().unwrap().contains(&index)
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        if let Some(entered) = self.0.entered.lock().unwrap().take() {
            let _ = entered.send(());
        }
        let gate = self.0.gate.lock().unwrap().take();
        if let Some(gate) = gate {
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
        } else {
            self.0.store(loader, index);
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

    fn show(&self, index: usize) {
        self.0.log.lock().unwrap().shown.push(index);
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
        third_decode_memory: None,
        decode_attempts: 2,
    }
}

fn loader_at(fake: &Arc<Fake>, decoder: Arc<dyn Decoder>, memory: MemoryPolicy) -> PageLoader {
    let mut config = Config::new(memory, decoder);
    config.prefetch_pages = 2;
    PageLoader::new(Source(Arc::clone(fake)), config).unwrap()
}

pub fn loader_with(fake: &Arc<Fake>, decoder: Arc<dyn Decoder>, cache_size: usize) -> PageLoader {
    loader_at(fake, decoder, policy(cache_size))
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

/// Waits for what no page status tells.
async fn eventually(done: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the condition holds in time");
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
async fn a_preload_setting_over_the_limit_of_the_planner_still_requests_pages() {
    let fake = Fake::stored(3);
    let mut config = Config::new(policy(1000), Arc::new(Scripted::new(10, Vec::new())));
    config.prefetch_pages = u32::MAX;
    let loader = PageLoader::new(Source(Arc::clone(&fake)), config).unwrap();
    loader.request(0).unwrap();
    until(&loader, 0, is_ready).await;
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
async fn the_source_hears_which_page_is_on_screen() {
    let fake = Fake::new(20);
    let loader = loader(&fake);
    // Until the viewer says which page it shows, the requested one is it.
    loader.request(3).unwrap();
    loader.request(4).unwrap();
    loader.set_start_page(9);
    // A page composed beside the shown one.
    loader.request(10).unwrap();
    loader.set_start_page(100);
    assert_eq!(fake.log.lock().unwrap().shown, [3, 4, 9, 19]);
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
    fake.store(&loader, 2);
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
async fn the_loader_counts_each_change_of_a_page_once() {
    let fake = Fake::stored(10);
    let loader = loader(&fake);
    let mut changes = loader.subscribe();
    // Pages the loader decodes ahead count as those a viewer asks for: each
    // gets its size, then its image, and the count follows the image.
    loader.set_start_page(4);
    for index in [4, 5, 6, 3] {
        until(&loader, index, is_ready).await;
    }
    tokio::time::timeout(
        Duration::from_secs(10),
        changes.wait_for(|count| *count >= 8),
    )
    .await
    .expect("the changes are counted")
    .expect("the loader is alive");
    assert_eq!(*changes.borrow(), 8);
    // A page that shows its image keeps it, and a waiting page waits on.
    loader.request(4).unwrap();
    loader.retry_page(9, false).unwrap();
    assert!(is_wait(&loader.pages()[9].status()));
    assert_eq!(*changes.borrow(), 8);
    assert_eq!(loader.take_changed(), BTreeSet::from([3, 4, 5, 6]));
    assert_eq!(loader.take_changed(), BTreeSet::new());
}

#[tokio::test]
async fn a_page_decoded_while_it_is_asked_for_is_not_decoded_again() {
    for _ in 0..300 {
        let fake = Fake::stored(3);
        let loader = loader(&fake);
        let mut changes = loader.subscribe();
        // The shown page is decoded at once, and the request finds the decode
        // running, just ended or shown.
        loader.set_start_page(0);
        loader.request(0).unwrap();
        for index in 0..3 {
            until(&loader, index, is_ready).await;
        }
        // Each page gets its size and its image once.
        changes.wait_for(|count| *count >= 6).await.unwrap();
        assert_eq!(*changes.borrow(), 6);
    }
}

#[derive(Debug, Default)]
struct Kept(Mutex<BTreeSet<u64>>);

impl Kept {
    fn images(&self) -> BTreeSet<u64> {
        self.0.lock().unwrap().clone()
    }
}

impl Renderer for Kept {
    fn upload(&self, id: u64, _content: &Content) -> bool {
        self.0.lock().unwrap().insert(id)
    }

    fn discard(&self, id: u64) {
        assert!(self.0.lock().unwrap().remove(&id), "discarded once");
    }
}

#[tokio::test]
async fn the_renderer_keeps_the_pixels_of_a_page_until_its_image_is_released() {
    let fake = Fake::stored(4);
    let kept = Arc::new(Kept::default());
    let mut config = Config::new(policy(1000), Arc::new(Scripted::new(10, Vec::new())));
    config.prefetch_pages = 1;
    config.renderer = Some(kept.clone());
    let loader = PageLoader::new(Source(Arc::clone(&fake)), config).unwrap();
    loader.request(0).unwrap();
    let first = ready_image(&until(&loader, 0, is_ready).await);
    let second = ready_image(&until(&loader, 1, is_ready).await);
    assert!(first.is_uploaded() && first.content().is_none());
    assert_eq!(first.allocation_size(), 10);
    assert_eq!(kept.images(), BTreeSet::from([first.id(), second.id()]));

    loader.retry_page(0, false).unwrap();
    let again = ready_image(
        &until(
            &loader,
            0,
            |status| matches!(status, PageStatus::Ready(image) if image.id() != first.id()),
        )
        .await,
    );
    assert_eq!(kept.images(), BTreeSet::from([second.id(), again.id()]));

    loader.close();
    assert!(kept.images().is_empty());
    assert!(!again.is_uploaded());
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
async fn a_retry_drops_the_image_of_a_decode_that_runs() {
    let fake = Fake::new(2);
    let decoder = Arc::new(Scripted::new(10, vec![Answer::Pixels(70)]));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    loader.retry_page(0, false).unwrap();
    release.send(()).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    assert_eq!(image.allocation_size(), 10, "the second decode is shown");
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn restart_releases_the_cache_and_decodes_the_held_pages_again() {
    let fake = Fake::new(4);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    loader.notify_failed(3, None);
    loader.restart();
    assert_eq!(image.users(), 0);
    assert!(image.content().is_none());
    assert!(is_wait(&loader.pages()[3].status()));
    until(
        &loader,
        0,
        |status| matches!(status, PageStatus::Ready(shown) if !Arc::ptr_eq(shown, &image)),
    )
    .await;
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 2);
    assert_eq!(fake.fetched(), [(0, false, false)]);
}

#[tokio::test]
async fn a_restart_drops_the_image_of_a_decode_that_runs() {
    let fake = Fake::new(2);
    let decoder = Arc::new(Scripted::new(10, vec![Answer::Pixels(70)]));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    loader.restart();
    release.send(()).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    assert_eq!(image.allocation_size(), 10, "the second decode is shown");
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 2);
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
    let (entered, release) = gated(&fake);
    loader.restart();
    entered.await.unwrap();
    assert!(is_wait(&loader.pages()[0].status()));
    assert_eq!(loader.pages()[0].size(), Some(size));
    assert_eq!(loader.pages()[1].size(), None);
    release.send(()).unwrap();
    until(&loader, 0, is_ready).await;
}

#[tokio::test]
async fn a_request_uses_the_image_a_viewer_still_draws_after_the_cache_gave_it_up() {
    let fake = Fake::new(4);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 20);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    let pin = image.pin().expect("the cache holds the image");
    loader.cancel_request(0);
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
    // The page is held again, so it is decoded once its last user is gone.
    loader.release_pin(0, pin);
    until(
        &loader,
        0,
        |status| matches!(status, PageStatus::Ready(shown) if !Arc::ptr_eq(shown, &image)),
    )
    .await;
    assert!(image.content().is_none());
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 4);
    assert_eq!(fake.fetched().len(), 3);
}

#[derive(Debug, Default)]
struct Switched(Mutex<Vec<bool>>);

impl Decoder for Switched {
    fn decode(&self, _source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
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
    let before = ready_image(&until(&loader, 0, is_ready).await);
    loader.set_crop_border(true);
    assert_eq!(*decoder.0.lock().unwrap(), [true]);
    // The page is held, so its new decode may end at any time.
    until(
        &loader,
        0,
        |status| matches!(status, PageStatus::Ready(shown) if !Arc::ptr_eq(shown, &before)),
    )
    .await;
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
async fn a_cancelled_request_lets_its_decode_finish() {
    let fake = Fake::new(3);
    let loader = loader(&fake);
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    loader.cancel_request(0);
    assert!(is_wait(&loader.pages()[0].status()));
    release.send(()).unwrap();
    until(&loader, 0, is_ready).await;
    // A page nobody holds is left alone.
    loader.cancel_request(0);
    loader.cancel_request(1);
    assert!(is_ready(&loader.pages()[0].status()));
    assert!(is_wait(&loader.pages()[1].status()));
}

#[tokio::test]
async fn a_second_source_ready_while_a_decode_runs_starts_no_second_decode() {
    let fake = Fake::new(2);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    fake.store(&loader, 0);
    release.send(()).unwrap();
    until(&loader, 0, is_ready).await;
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_page_stored_again_while_it_is_cached_is_decoded_again() {
    let fake = Fake::new(2);
    let loader = loader(&fake);
    loader.request(0).unwrap();
    let first = ready_image(&until(&loader, 0, is_ready).await);
    loader.notify_percent(0, 0.5);
    fake.store(&loader, 0);
    let second = ready_image(&until(&loader, 0, is_ready).await);
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(first.users(), 0, "the replaced image was released");
}

#[tokio::test]
async fn a_failed_page_waits_again_once_its_bytes_are_stored() {
    let fake = Fake::new(3);
    let loader = loader(&fake);
    fake.fail_fetch.store(true, Ordering::SeqCst);
    loader.request(1).unwrap();
    assert_eq!(
        failure(&loader.pages()[1].status()).as_deref(),
        Some("fetch failed")
    );
    fake.store(&loader, 1);
    until(&loader, 1, is_ready).await;
    assert_eq!(fake.fetched(), [(1, false, false)]);
}

#[tokio::test]
async fn the_cache_gives_up_the_page_needed_last_and_the_page_waits_again() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(40, Vec::new()));
    let loader = loader_with(&fake, decoder, 100);
    let mut images = Vec::new();
    for index in 0..3 {
        loader.request(index).unwrap();
        images.push(ready_image(&until(&loader, index, is_ready).await));
        loader.cancel_request(index);
    }
    until(&loader, 0, is_wait).await;
    assert_eq!(images[0].users(), 0);
    assert!(images[0].content().is_none());
    assert!(is_ready(&loader.pages()[1].status()));
    assert!(is_ready(&loader.pages()[2].status()));
}

#[tokio::test]
async fn a_held_page_stays_cached_beyond_the_capacity_until_its_request_is_cancelled() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(40, Vec::new()));
    let loader = loader_with(&fake, decoder, 100);
    let mut images = Vec::new();
    for index in 0..3 {
        loader.request(index).unwrap();
        images.push(ready_image(&until(&loader, index, is_ready).await));
    }
    for (index, image) in images.iter().enumerate() {
        assert!(is_ready(&loader.pages()[index].status()));
        assert_eq!(image.users(), 1, "the cache holds page {index}");
    }
    loader.cancel_request(0);
    assert!(is_wait(&loader.pages()[0].status()));
    assert!(images[0].content().is_none());
    assert!(is_ready(&loader.pages()[1].status()));
    assert!(is_ready(&loader.pages()[2].status()));
}

#[tokio::test]
async fn a_page_a_viewer_draws_stays_ready_when_the_cache_gives_it_up() {
    let fake = Fake::new(6);
    let decoder = Arc::new(Scripted::new(40, Vec::new()));
    let loader = loader_with(&fake, decoder, 100);
    loader.request(0).unwrap();
    let drawn = ready_image(&until(&loader, 0, is_ready).await);
    let pin = drawn.pin().unwrap();
    loader.cancel_request(0);
    for index in 1..3 {
        loader.request(index).unwrap();
        until(&loader, index, is_ready).await;
    }
    assert!(is_ready(&loader.pages()[0].status()));
    assert_eq!(drawn.users(), 1);
    assert!(drawn.content().is_some());
    loader.release_pin(0, pin);
    assert!(is_wait(&loader.pages()[0].status()));
    assert!(drawn.content().is_none());
}

#[tokio::test]
async fn a_decode_the_cache_has_no_room_for_only_leaves_the_size_of_the_page() {
    let fake = Fake::new(3);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 10);
    let (entered, release) = gated(&fake);
    loader.request(0).unwrap();
    entered.await.unwrap();
    // The reader moves on while page 0 decodes: page 1 takes the cache.
    loader.cancel_request(0);
    loader.request(1).unwrap();
    until(&loader, 1, is_ready).await;
    assert_eq!(loader.pages()[0].size(), None);
    release.send(()).unwrap();
    eventually(|| loader.pages()[0].size().is_some()).await;
    assert!(is_wait(&loader.pages()[0].status()));
    // The page is in the window behind the held one, but its image would
    // not fit beside it.
    loader.set_start_page(1);
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(is_wait(&loader.pages()[0].status()));
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 2);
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
        loader.cancel_request(index);
    }
    until(&loader, 0, is_wait).await;
    until(&loader, 1, is_wait).await;
    let big = ready_image(&loader.pages()[2].status());
    assert_eq!(big.users(), 1);
    assert!(big.content().is_some());
}

#[tokio::test]
async fn a_memory_failure_trims_idle_pages_and_decodes_again() {
    let fake = Fake::new(8);
    let decoder = Arc::new(Scripted::new(
        10,
        vec![
            Answer::Pixels(10),
            Answer::Pixels(10),
            Answer::Pixels(10),
            Answer::Memory,
        ],
    ));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    // Page 0 is drawn, page 1 is idle and page 5 is held.
    loader.request(0).unwrap();
    let drawn = ready_image(&until(&loader, 0, is_ready).await);
    let _pin = drawn.pin().unwrap();
    loader.cancel_request(0);
    loader.request(1).unwrap();
    let idle = ready_image(&until(&loader, 1, is_ready).await);
    loader.cancel_request(1);
    loader.request(5).unwrap();
    until(&loader, 5, is_ready).await;
    loader.request(6).unwrap();
    until(&loader, 6, is_ready).await;
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 5);
    until(&loader, 1, is_wait).await;
    assert!(idle.content().is_none());
    assert!(
        is_ready(&loader.pages()[0].status()),
        "the drawn page is kept"
    );
    assert!(
        is_ready(&loader.pages()[5].status()),
        "the held page is kept"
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
    fn decode(&self, _source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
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
        loader.request(index).unwrap();
    }
    for index in 0..4 {
        until(&loader, index, is_ready).await;
    }
    assert_eq!(counting.peak.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_pages_around_the_shown_one_are_decoded_before_a_viewer_asks() {
    let fake = Fake::stored(10);
    let decoder = Arc::new(Scripted::new(10, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 1000);
    // Two pages ahead and one behind.
    loader.set_start_page(4);
    for index in [4, 5, 6, 3] {
        until(&loader, index, is_ready).await;
    }
    assert!(is_wait(&loader.pages()[7].status()));
    assert!(is_wait(&loader.pages()[2].status()));
    // Going back turns the window around.
    loader.set_start_page(3);
    for index in [2, 1] {
        until(&loader, index, is_ready).await;
    }
    assert!(is_wait(&loader.pages()[0].status()));
    assert!(is_wait(&loader.pages()[7].status()));
    // The window ends with the pages.
    loader.set_start_page(9);
    for index in [9, 8] {
        until(&loader, index, is_ready).await;
    }
    loader.set_start_page(0);
    until(&loader, 0, is_ready).await;
    assert!(is_wait(&loader.pages()[7].status()));
    assert_eq!(fake.fetched(), []);
    assert_eq!(decoder.calls.load(Ordering::SeqCst), 9);
}

#[derive(Debug, Default)]
struct Order(Mutex<Vec<u8>>);

impl Decoder for Order {
    fn decode(&self, source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
        self.0.lock().unwrap().push(source[0]);
        Ok(content(10))
    }
}

#[tokio::test]
async fn held_pages_are_decoded_nearest_first_one_behind_as_if_twice_as_far_and_the_window_last() {
    let fake = Fake::stored(12);
    let order = Arc::new(Order::default());
    let memory = MemoryPolicy {
        cache_size: 1000,
        decode_concurrency: 1,
        third_decode_memory: None,
        decode_attempts: 1,
    };
    let loader = loader_at(&fake, order.clone(), memory);
    // The one decoder is busy with the shown page while the viewers ask.
    let (entered, release) = gated(&fake);
    loader.set_start_page(6);
    entered.await.unwrap();
    for index in [2, 9, 5, 8] {
        loader.request(index).unwrap();
    }
    release.send(()).unwrap();
    for index in [7, 4] {
        until(&loader, index, is_ready).await;
    }
    // Page 5, one page behind, counts as far as page 8, two pages ahead,
    // and the one ahead is first; the window of two pages past the held
    // ones and one behind comes last.
    assert_eq!(*order.0.lock().unwrap(), [6, 8, 5, 9, 2, 7, 4]);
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
    // Three pages fit in the cache, which two decoders fill.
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
                    loader.cancel_request(gone);
                }
            }
        }
        for (index, pin) in pins.drain() {
            loader.release_pin(index, pin);
        }
        for index in 0..24 {
            loader.cancel_request(index);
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
        fn decode(&self, _source: Vec<u8>, _rendition: Rendition) -> Result<Content, DecodeError> {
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
    loader.cancel_request(0);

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
