use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_net::gallery::GallerySite;

use super::cancel::Cancel;
use super::cancel::Reason;
use super::{Fetching, Queen};
use crate::config::{Config, Services};
use crate::event::{Mode, PageState};
use crate::gallery::Gallery;
use crate::info;
use crate::storage::HostDownloads;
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

/// A ready queen of three pages over `downloads` below `temp`.
async fn three_pages(temp: &std::path::Path) -> Arc<Queen> {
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
        image_cache: Arc::new(MemoryCache::default()),
        info_cache,
    };
    let queen = Queen::new(services, Config::new(GallerySite::Public).fixed(), gallery);
    queen.await_ready().await.unwrap();
    queen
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
