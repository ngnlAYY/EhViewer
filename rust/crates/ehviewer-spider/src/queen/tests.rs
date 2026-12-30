use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar, Route};
use ehviewer_net::cache_keys::image_key;
use ehviewer_net::gallery::GallerySite;
use ehviewer_testing::closed_origin;
use ehviewer_testing::site::HOSTS;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::cancel::Cancel;
use super::cancel::Reason;
use super::fetch::with_skip_key;
use super::reuse::Settled;
use super::{Fetching, Queen, STORED_CHECKS};
use crate::config::{Config, Services};
use crate::event::{Mode, PageState};
use crate::gallery::Gallery;
use crate::info;
use crate::storage::{Blob, BlobCache, Directory, Downloads, HostDownloads};
use crate::testing::{MemoryCache, summary};
use ehviewer_locks::Locked;

#[tokio::test]
async fn only_the_first_cancellation_reason_sticks_and_waiters_wake() {
    let cancel = Cancel::new();
    assert_eq!(cancel.reason(), None);

    cancel.cancel(Reason::ForceRetry);
    cancel.cancel(Reason::Dropped);
    assert_eq!(cancel.reason(), Some(Reason::ForceRetry));
    assert_eq!(cancel.cancelled().await, Reason::ForceRetry);

    let result = cancel
        .run(async {
            tokio::time::sleep(Duration::from_secs(60)).await;
            1
        })
        .await;
    assert_eq!(result, Err(Reason::ForceRetry));
}

/// A read cache that does something once, while a page is looked for in it.
#[derive(Default)]
struct Meanwhile {
    cache: MemoryCache,
    act: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl BlobCache for Meanwhile {
    fn contains(&self, key: &str) -> bool {
        let act = self.act.locked().take();
        if let Some(act) = act {
            act();
        }
        self.cache.contains(key)
    }

    fn read(&self, key: &str) -> io::Result<Option<Blob>> {
        self.cache.read(key)
    }

    fn write(&self, key: &str, tag: &str, data: &[u8]) -> io::Result<()> {
        self.cache.write(key, tag, data)
    }

    fn update(
        &self,
        key: &str,
        tag: &str,
        change: &mut dyn FnMut(Option<Blob>) -> Vec<u8>,
    ) -> io::Result<()> {
        self.cache.update(key, tag, change)
    }

    fn remove(&self, key: &str) -> bool {
        self.cache.remove(key)
    }
}

/// A ready queen of three pages over `downloads` below `temp`.
async fn three_pages(temp: &std::path::Path) -> Arc<Queen> {
    three_pages_over(temp, Arc::new(MemoryCache::default())).await
}

/// A ready queen of three pages over `image_cache` and the downloads below
/// `temp`.
async fn three_pages_over(temp: &std::path::Path, image_cache: Arc<dyn BlobCache>) -> Arc<Queen> {
    queen_over(temp, 3, image_cache, Config::new(GallerySite::Public)).await
}

/// A ready queen of `pages` pages over `image_cache` and the downloads below
/// `temp`.
async fn queen_over(
    temp: &std::path::Path,
    pages: i32,
    image_cache: Arc<dyn BlobCache>,
    config: Config,
) -> Arc<Queen> {
    let downloads = Arc::new(HostDownloads::new(temp));
    queen_with(downloads, pages, image_cache, config).await
}

/// A ready queen of `pages` pages over `downloads` and `image_cache`.
async fn queen_with(
    downloads: Arc<dyn Downloads>,
    pages: i32,
    image_cache: Arc<dyn BlobCache>,
    config: Config,
) -> Arc<Queen> {
    let info_cache = Arc::new(MemoryCache::default());
    let mut gallery = Gallery {
        summary: summary(1, "Title"),
        tag_groups: None,
    };
    gallery.summary.page_count = pages;
    info::write_cache(
        info_cache.as_ref(),
        &SpiderInfo {
            gid: 1,
            token: gallery.summary.token.clone(),
            pages,
            p_token_map: BTreeMap::new(),
            preview_per_page: -1,
        },
    );
    let mut http = HttpConfig::new("141.0.7390.122");
    // Nothing a job asks of the site leaves the machine.
    let origin = closed_origin();
    http.routes = HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: origin.clone(),
        })
        .collect();
    let services = Services {
        engine: Engine::new(http, Arc::new(MemoryJar::new())).unwrap(),
        downloads,
        image_cache,
        info_cache,
    };
    let queen = Queen::new(services, config.fixed(), gallery);
    queen.await_ready().await.unwrap();
    queen
}

// A transfer that began while the gallery was only read ends in the read cache.
#[tokio::test]
async fn a_page_is_finished_in_a_download_only_with_its_file() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    queen.acquire(Mode::Download).unwrap();
    {
        // Holds the jobs of the download, so only these calls record.
        let _order = queen.p_token_lock.lock().await;
        queen.update_mode().await;
        queen
            .services
            .image_cache
            .write(&image_key(1, 0), "png", b"cached")
            .unwrap();
        // Without the download's jobs, these calls are the ones of the pages.
        queen.core.locked().jobs.clear();
        queen.settle_finished(0, 0, &Cancel::new()).await;
        queen.settle_finished(1, 0, &Cancel::new()).await;
        assert_eq!(queen.page_state(0), PageState::Finished);
        assert_eq!(queen.page_state(1), PageState::Failed);
    }
    let directory = queen.den.directory().unwrap();
    assert_eq!(directory.read_file("00000001.png").unwrap(), b"cached");
}

#[tokio::test]
async fn a_page_of_a_directory_that_was_let_go_of_is_to_be_fetched_again() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    let forgotten = queen.den.forgotten();
    queen.let_go_of_directory();
    let settled = queen.settle_finished(0, forgotten, &Cancel::new()).await;
    assert!(matches!(settled, Settled::Gone));
    assert_eq!(queen.page_state(0), PageState::None);
}

#[tokio::test]
async fn a_page_whose_directory_cannot_be_listed_fails() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    queen.acquire(Mode::Download).unwrap();
    // Holds the jobs of the download, so only this call records.
    let _order = queen.p_token_lock.lock().await;
    queen.update_mode().await;
    let directory = temp.path().join("1-Title");
    std::fs::remove_dir_all(&directory).unwrap();
    std::fs::write(&directory, b"no directory").unwrap();
    // Without the download's job, this call is the one of the page.
    queen.core.locked().jobs.clear();
    queen.settle_finished(0, 0, &Cancel::new()).await;
    assert_eq!(queen.page_state(0), PageState::Failed);
}

#[tokio::test]
async fn a_download_that_begins_while_a_page_is_looked_for_gets_its_file() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Arc::new(Meanwhile::default());
    let queen = three_pages_over(temp.path(), cache.clone()).await;
    let forgotten = queen.den.forgotten();
    queen.let_go_of_directory();
    cache.write(&image_key(1, 0), "png", b"cached").unwrap();
    let den = Arc::clone(&queen.den);
    let summary = queen.gallery().summary;
    *cache.act.locked() = Some(Box::new(move || {
        den.set_mode(Mode::Download, &summary).unwrap();
    }));
    queen.settle_finished(0, forgotten, &Cancel::new()).await;
    assert_eq!(queen.page_state(0), PageState::Finished);
    let directory = queen.den.directory().expect("the download's directory");
    assert_eq!(directory.read_file("00000001.png").unwrap(), b"cached");
}

// A job records its page's outcome before its task ends, so a request from
// another thread can find the job of a failed page still running.
#[tokio::test]
async fn a_failed_page_of_a_download_gets_a_new_job_while_its_old_one_winds_down() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    // Nothing is awaited from here on, so neither job runs.
    let winding = {
        let mut core = queen.core.locked();
        core.fetching = Fetching::Everything;
        queen.launch_job(&mut core, 0, false, false);
        core.states[0] = PageState::Failed;
        core.downloaded = 1;
        core.jobs[&0].finished()
    };
    queen.request(0, false, false).unwrap();
    let core = queen.core.locked();
    assert!(!core.jobs[&0].finished().same_channel(&winding));
    assert_eq!((core.states[0], core.downloaded), (PageState::None, 0));
}

#[tokio::test]
async fn a_failed_page_being_read_gets_a_new_job_while_its_old_one_winds_down() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    // Nothing is awaited from here on, so neither job runs.
    let winding = {
        let mut core = queen.core.locked();
        queen.launch_job(&mut core, 0, false, false);
        core.states[0] = PageState::Failed;
        core.downloaded = 1;
        core.jobs[&0].finished()
    };
    queen.request(0, false, false).unwrap();
    let core = queen.core.locked();
    assert!(!core.jobs[&0].finished().same_channel(&winding));
    assert_eq!((core.states[0], core.downloaded), (PageState::None, 0));
}

// The next preload can ask for a page again before the job that the last one
// cancelled has run.
#[tokio::test]
async fn a_dropped_job_leaves_the_page_to_the_job_that_follows_it() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    queen.acquire(Mode::Read).unwrap();
    // Holds the new job before it asks the site for anything.
    let _order = queen.p_token_lock.lock().await;
    let mut events = queen.subscribe();
    queen.preload(&[0], &(0..=0)).unwrap();
    let dropped = queen.core.locked().jobs[&0].finished();
    queen.preload(&[], &(1..=2)).unwrap();
    queen.preload(&[0], &(0..=0)).unwrap();
    super::job::wait(dropped).await;
    assert_eq!(queen.page_state(0), PageState::None);
    assert!(events.try_recv().is_err());
}

/// A read cache that reports every look for a page and waits for the test to
/// answer it.
struct AskedCache {
    asked: UnboundedSender<()>,
    answer: Mutex<Receiver<bool>>,
}

impl BlobCache for AskedCache {
    fn contains(&self, _key: &str) -> bool {
        let _ = self.asked.send(());
        // Without the sender nothing is held, so a failing test does not hang.
        self.answer.locked().recv().unwrap_or(false)
    }

    fn read(&self, _key: &str) -> io::Result<Option<Blob>> {
        Ok(None)
    }

    fn write(&self, _key: &str, _tag: &str, _data: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn update(
        &self,
        _key: &str,
        _tag: &str,
        _change: &mut dyn FnMut(Option<Blob>) -> Vec<u8>,
    ) -> io::Result<()> {
        Ok(())
    }

    fn remove(&self, _key: &str) -> bool {
        false
    }
}

/// A ready queen of eight pages with one worker over a cache the test answers
/// for, with what is asked of it and where the answers go.
async fn asked_queen(temp: &std::path::Path) -> (Arc<Queen>, UnboundedReceiver<()>, Sender<bool>) {
    let (asked, looking) = unbounded_channel();
    let (answers, answer) = channel();
    let cache = Arc::new(AskedCache {
        asked,
        answer: Mutex::new(answer),
    });
    let mut config = Config::new(GallerySite::Public);
    config.threads = 1;
    (queen_over(temp, 8, cache, config).await, looking, answers)
}

#[tokio::test]
async fn a_page_whose_directory_went_during_the_look_waits_on_for_its_worker() {
    let temp = tempfile::tempdir().unwrap();
    let (queen, mut looking, answers) = asked_queen(temp.path()).await;
    let worker = queen.workers.join(0, false).worker().await.unwrap();
    queen.preload(&[0], &(0..=7)).unwrap();
    let job = queen.core.locked().jobs[&0].finished();
    looking.recv().await.unwrap();
    queen.let_go_of_directory();
    // The look finds the page, which is gone when it is settled.
    answers.send(true).unwrap();
    looking.recv().await.unwrap();
    answers.send(false).unwrap();
    // The job asks again once it has its worker.
    answers.send(true).unwrap();
    drop(worker);
    super::job::wait(job).await;
    assert_eq!(queen.page_state(0), PageState::Finished);
}

#[tokio::test]
async fn at_most_four_waiting_jobs_look_for_their_pages_at_once() {
    let temp = tempfile::tempdir().unwrap();
    let (queen, mut looking, answers) = asked_queen(temp.path()).await;
    // No worker is ever free, so every job only waits and looks.
    let _worker = queen.workers.join(0, false).worker().await.unwrap();
    queen.preload(&[0, 1, 2, 3, 4, 5, 6, 7], &(0..=7)).unwrap();
    for _ in 0..STORED_CHECKS {
        looking.recv().await.unwrap();
    }
    assert_eq!(queen.checks.available_permits(), 0);
    drop(answers);
    for _ in STORED_CHECKS..8 {
        looking.recv().await.unwrap();
    }
}

#[tokio::test]
async fn a_download_replaces_the_winding_jobs_of_pages_in_a_final_state() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    // Holds every job before it records anything.
    let _order = queen.p_token_lock.lock().await;
    let winding: Vec<_> = {
        let mut core = queen.core.locked();
        for index in 0..3 {
            queen.launch_job(&mut core, index, false, false);
        }
        core.states = vec![
            PageState::Failed,
            PageState::Finished,
            PageState::Downloading,
        ];
        core.finished = 1;
        core.downloaded = 2;
        (0..3).map(|index| core.jobs[&index].finished()).collect()
    };
    queen.acquire(Mode::Download).unwrap();
    queen.update_mode().await;
    let core = queen.core.locked();
    let replaced: Vec<bool> = (0..3)
        .map(|index| !core.jobs[&index].finished().same_channel(&winding[index]))
        .collect();
    assert_eq!(replaced, [true, true, false]);
}

#[tokio::test]
async fn a_job_that_another_has_followed_records_no_stored_page() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    queen
        .services
        .image_cache
        .write(&image_key(1, 0), "png", b"cached")
        .unwrap();
    // Nothing is fetched by the page's job while this is held.
    let _order = queen.p_token_lock.lock().await;
    queen.launch_job(&mut queen.core.locked(), 0, true, false);
    let settled = queen.settle_finished(0, 0, &Cancel::new()).await;
    assert!(matches!(settled, Settled::Done));
    assert_eq!(queen.page_state(0), PageState::None);
}

#[tokio::test]
async fn a_marker_in_place_of_a_token_is_not_one() {
    let temp = tempfile::tempdir().unwrap();
    let queen = three_pages(temp.path()).await;
    if let Some(info) = queen.info.locked().as_mut() {
        info.p_token_map.insert(0, "failed".to_owned());
        info.p_token_map.insert(1, "0123456789".to_owned());
    }
    assert_eq!(queen.p_token(0).await, None);
    assert_eq!(queen.p_token(1).await.as_deref(), Some("0123456789"));
}

#[test]
fn the_skip_key_joins_the_query_of_the_original() {
    assert_eq!(
        with_skip_key("https://h.example/fullimg/1/a.jpg", "1-2"),
        "https://h.example/fullimg/1/a.jpg?nl=1-2"
    );
    assert_eq!(
        with_skip_key("https://h.example/fullimg.php?gid=1", "1-2"),
        "https://h.example/fullimg.php?gid=1&nl=1-2"
    );
}

/// Downloads whose directory is made while the queen's download is given up.
struct GivenUp {
    inner: HostDownloads,
    queen: OnceLock<Weak<Queen>>,
}

impl Downloads for GivenUp {
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        if create && let Some(queen) = self.queen.get().and_then(Weak::upgrade) {
            queen.release(Mode::Download).unwrap();
        }
        self.inner.directory(gallery, create)
    }

    fn artists_written(&self, _gid: i64, _artists: &[String]) {}
}

#[tokio::test]
async fn a_download_given_up_while_its_directory_is_made_is_not_started() {
    let temp = tempfile::tempdir().unwrap();
    let downloads = Arc::new(GivenUp {
        inner: HostDownloads::new(temp.path()),
        queen: OnceLock::new(),
    });
    let queen = queen_with(
        downloads.clone(),
        3,
        Arc::new(MemoryCache::default()),
        Config::new(GallerySite::Public),
    )
    .await;
    downloads.queen.set(Arc::downgrade(&queen)).unwrap();
    queen.acquire(Mode::Read).unwrap();
    queen.acquire(Mode::Download).unwrap();
    queen.update_mode().await;
    let core = queen.core.locked();
    assert!(core.jobs.is_empty());
    assert!(!core.download_mode);
}
