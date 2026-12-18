//! The progress reports of a run against a manager over temporary files.

use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{Config, Event as Spider, Gallery, Queen, Registry, Services};
use tokio::sync::mpsc::UnboundedReceiver;

use super::{Progress, count};
use crate::event::Event;
use crate::queue::speed::Speed;
use crate::queue::{Current, Manager, Pacing};
use crate::testing::{Fixture, add, fixture, summary};

const GID: i64 = 7;
const TOKEN: u64 = 3;

struct Rig {
    fixture: Fixture,
    manager: Arc<Manager>,
    events: UnboundedReceiver<Event>,
    services: Services,
}

/// A manager whose current run is `TOKEN`, downloading gallery `GID`.
fn rig() -> Rig {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let engine = Engine::new(
        HttpConfig::new("141.0.7390.122"),
        Arc::new(MemoryJar::new()),
    )
    .unwrap();
    let services = Services {
        engine: engine.clone(),
        downloads: fixture.library.clone(),
        image_cache: Arc::new(DiskCache::images(fixture.temp.path().join("images"), 64).unwrap()),
        info_cache: Arc::new(DiskCache::info(fixture.temp.path().join("info")).unwrap()),
    };
    let registry = Arc::new(Registry::new(
        services.clone(),
        Config::new(GallerySite::Public).fixed(),
    ));
    let manager = Manager::new(
        fixture.library.clone(),
        registry,
        engine,
        Arc::new(|| GallerySite::Public),
        Pacing::default(),
    )
    .unwrap();
    manager.queue.lock().unwrap().current = Some(Current {
        gallery_id: GID,
        token: TOKEN,
        task: None,
        held: None,
    });
    let events = fixture.library.subscribe();
    Rig {
        fixture,
        manager,
        events,
        services,
    }
}

fn queen(rig: &Rig) -> Arc<Queen> {
    Queen::new(
        rig.services.clone(),
        Config::new(GallerySite::Public).fixed(),
        Gallery {
            summary: summary(GID, "Title"),
            tag_groups: None,
        },
    )
}

fn speed_report() -> Progress {
    Progress::Speed {
        bytes_per_second: 1500,
        transfers: Vec::new(),
    }
}

#[tokio::test]
async fn a_speed_report_of_the_current_run_is_applied_and_announced() {
    let mut rig = rig();
    rig.manager.report(TOKEN, speed_report()).await;
    assert_eq!(rig.fixture.library.item(GID).unwrap().speed, 1500);
    assert!(matches!(rig.events.try_recv(), Ok(Event::Progress(_))));
    assert!(matches!(rig.events.try_recv(), Ok(Event::Changed(_))));
}

#[tokio::test]
async fn a_report_of_an_earlier_run_changes_nothing() {
    let mut rig = rig();
    rig.manager.report(TOKEN - 1, speed_report()).await;
    assert_eq!(rig.fixture.library.item(GID).unwrap().speed, -1);
    assert!(rig.events.try_recv().is_err());
}

#[tokio::test]
async fn a_report_of_a_removed_download_changes_nothing() {
    let mut rig = rig();
    rig.fixture.library.remove(&[GID]).unwrap();
    assert!(matches!(rig.events.try_recv(), Ok(Event::Removed(_))));
    rig.manager.report(TOKEN, speed_report()).await;
    assert!(rig.events.try_recv().is_err());
}

#[tokio::test]
async fn a_page_report_counts_the_pages_of_the_run() {
    let mut rig = rig();
    rig.manager
        .report(
            TOKEN,
            Progress::Page {
                finished: 2,
                downloaded: 1,
                total: 5,
                stored: false,
            },
        )
        .await;
    let item = rig.fixture.library.item(GID).unwrap();
    assert_eq!((item.finished, item.downloaded, item.total), (2, 1, 5));
    assert_eq!(item.state, DownloadState::None);
    assert!(matches!(rig.events.try_recv(), Ok(Event::Changed(_))));
    assert_eq!(count(usize::MAX), i32::MAX);
}

#[tokio::test]
async fn a_page_that_is_ready_changes_nothing() {
    let mut rig = rig();
    let queen = queen(&rig);
    let mut speed = Speed::new(std::time::Duration::from_secs(1));
    let over = rig
        .manager
        .follow(
            TOKEN,
            &queen,
            &mut speed,
            Spider::PageReady { index: 0 },
            false,
        )
        .await;
    assert!(!over);
    assert!(rig.events.try_recv().is_err());
}

#[tokio::test]
async fn a_gallery_without_a_usable_directory_prunes_nothing_and_is_not_archived() {
    let rig = rig();
    let queen = queen(&rig);
    rig.manager.prune(&queen, 3).await;
    assert!(!rig.manager.archive(&queen, 3).await);
    rig.fixture
        .library
        .lists()
        .get_mut(GID)
        .expect("the download is listed")
        .dirname = Some("two/components".to_owned());
    rig.manager.prune(&queen, 3).await;
    assert!(!rig.manager.archive(&queen, 3).await);
    let directories = std::fs::read_dir(rig.fixture.downloads()).unwrap();
    assert_eq!(directories.count(), 0);
}

#[test]
fn a_runtime_that_shut_down_prunes_nothing_and_archives_nothing() {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    };
    let setup = runtime();
    let (rig, queen) = setup.block_on(async {
        let rig = rig();
        let queen = queen(&rig);
        (rig, queen)
    });
    let dead = runtime();
    let handle = dead.handle().clone();
    dead.shutdown_background();
    let _guard = handle.enter();
    let mut context = Context::from_waker(Waker::noop());
    let pruned = pin!(rig.manager.prune(&queen, 3)).poll(&mut context);
    assert_eq!(pruned, Poll::Ready(()));
    let archived = pin!(rig.manager.archive(&queen, 3)).poll(&mut context);
    assert_eq!(archived, Poll::Ready(false));
}
