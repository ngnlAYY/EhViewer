use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_net::cache_keys::image_key;
use ehviewer_net::gallery::GallerySite;

use super::cancel::Cancel;
use super::cancel::Reason;
use super::reuse::Settled;
use super::{Fetching, Queen};
use crate::config::{Config, Services};
use crate::event::{Mode, PageState};
use crate::gallery::Gallery;
use crate::info;
use crate::storage::{Blob, BlobCache, HostDownloads};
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

async fn three_pages_over(temp: &std::path::Path, image_cache: Arc<dyn BlobCache>) -> Arc<Queen> {
    let info_cache = Arc::new(MemoryCache::default());
    let gallery = Gallery {
        summary: summary(1, "Title"),
        tag_groups: None,
    };
    info::write_cache(
        info_cache.as_ref(),
        &SpiderInfo {
            gid: 1,
            token: gallery.summary.token.clone(),
            pages: 3,
            p_token_map: BTreeMap::new(),
            preview_per_page: -1,
        },
    );
    let http = HttpConfig::new("141.0.7390.122");
    let services = Services {
        engine: Engine::new(http, Arc::new(MemoryJar::new())).unwrap(),
        downloads: Arc::new(HostDownloads::new(temp)),
        image_cache,
        info_cache,
    };
    let queen = Queen::new(services, Config::new(GallerySite::Public).fixed(), gallery);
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
        queen.settle_finished(0, 0).await;
        queen.settle_finished(1, 0).await;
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
    let settled = queen.settle_finished(0, forgotten).await;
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
    queen.settle_finished(0, 0).await;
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
    queen.settle_finished(0, forgotten).await;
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
