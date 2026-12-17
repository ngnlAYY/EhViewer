use std::io::Write;
use std::sync::Arc;

use ehviewer_domain::download::progress::DownloadProgressSnapshot;
use ehviewer_domain::download::{
    DownloadEntry, DownloadQueueError, DownloadQueuePlan, DownloadQueueSnapshot, DownloadState,
    DownloadStateChange,
};
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{Config, Downloads, Gallery, Mode, Queen, Registry, Services};

use super::commands::Completion;
use super::{Current, Held, Manager, Pacing};
use crate::error::Error;
use crate::testing::{Fixture, add, fixture, summary};

const GID: i64 = 7;

fn build(fixture: &Fixture) -> (Arc<Manager>, Services) {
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
    (manager, services)
}

#[tokio::test]
async fn complete_and_detach_reject_mismatched_plan_and_current_entry() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = build(&fixture);
    manager.queue.lock().unwrap().current = Some(Current {
        gallery_id: GID,
        token: 1,
        task: None,
        held: None,
    });

    assert_eq!(
        manager.detach(999, false).await.unwrap_err().to_string(),
        Error::Queue(DownloadQueueError::FinishNotCurrent {
            gallery_id: 999,
            current: Some(GID),
        })
        .to_string()
    );
    assert_eq!(manager.current(), Some(GID));

    let plan = DownloadQueuePlan {
        snapshot: DownloadQueueSnapshot {
            entries: vec![DownloadEntry {
                gallery_id: GID,
                state: DownloadState::Failed,
            }],
            waiting: Vec::new(),
            current: None,
        },
        changes: Vec::new(),
        start_gallery_id: None,
        cancel_gallery_id: None,
    };
    let completion = Completion {
        gallery_id: GID,
        finished: 1,
        downloaded: 1,
        total: 1,
        failed: false,
    };
    assert!(matches!(
        manager.complete(&plan, &completion).await,
        Err(Error::InvalidInput)
    ));

    let finished_plan = DownloadQueuePlan {
        snapshot: DownloadQueueSnapshot {
            entries: vec![DownloadEntry {
                gallery_id: GID,
                state: DownloadState::Finished,
            }],
            waiting: Vec::new(),
            current: None,
        },
        changes: Vec::new(),
        start_gallery_id: None,
        cancel_gallery_id: None,
    };
    manager.queue.lock().unwrap().current = None;
    assert!(matches!(
        manager.complete(&finished_plan, &completion).await,
        Err(Error::Queue(DownloadQueueError::FinishNotCurrent {
            gallery_id: GID,
            current: None,
        }))
    ));
}

#[tokio::test]
async fn apply_rejects_unknown_gallery_ids_and_attach_ignores_stale_tokens() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = build(&fixture);
    let empty_plan = DownloadQueuePlan {
        snapshot: DownloadQueueSnapshot {
            entries: Vec::new(),
            waiting: Vec::new(),
            current: None,
        },
        changes: Vec::new(),
        start_gallery_id: None,
        cancel_gallery_id: None,
    };
    let cancel_plan = DownloadQueuePlan {
        cancel_gallery_id: Some(999),
        ..empty_plan.clone()
    };
    assert!(manager.apply(cancel_plan, None).await.is_err());

    let missing_completion = Completion {
        gallery_id: 999,
        finished: 0,
        downloaded: 0,
        total: 1,
        failed: false,
    };
    assert!(matches!(
        manager
            .apply(empty_plan.clone(), Some(missing_completion))
            .await,
        Err(Error::InvalidInput)
    ));

    let change_plan = DownloadQueuePlan {
        changes: vec![DownloadStateChange {
            gallery_id: 999,
            previous: DownloadState::None,
            current: DownloadState::Waiting,
        }],
        ..empty_plan.clone()
    };
    assert!(matches!(
        manager.apply(change_plan, None).await,
        Err(Error::InvalidInput)
    ));

    let start_plan = DownloadQueuePlan {
        start_gallery_id: Some(999),
        ..empty_plan
    };
    assert!(matches!(
        manager.apply(start_plan, None).await,
        Err(Error::InvalidInput)
    ));

    manager.take_progress(
        999,
        &DownloadProgressSnapshot {
            state: DownloadState::Finished,
            speed_bytes_per_second: -1,
            remaining_milliseconds: -1,
            finished: 1,
            downloaded: 1,
            total: 1,
            page_counter: 0,
        },
    );
    let noop = tokio::spawn(async {});
    manager.attach_task(999, noop, None);
}

#[tokio::test]
async fn release_logs_unregistered_queen_and_corrupt_archive_cleanup_errors() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, services) = build(&fixture);
    let item = summary(GID, "Title");
    let gallery = Gallery {
        summary: item.clone(),
        tag_groups: None,
    };

    let unregistered = Queen::new(
        services,
        Config::new(GallerySite::Public).fixed(),
        gallery.clone(),
    );
    manager
        .release(Held {
            queen: unregistered,
            save_as_cbz: false,
        })
        .await;

    let directory = Downloads::directory(fixture.library.as_ref(), &item, true)
        .unwrap()
        .unwrap();
    directory
        .create(&format!("{GID}.cbz"))
        .unwrap()
        .write_all(b"corrupt")
        .unwrap();
    directory
        .create("00000001.jpg")
        .unwrap()
        .write_all(b"page")
        .unwrap();
    let gallery_dir = std::fs::read_dir(fixture.downloads())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::create_dir(gallery_dir.join(".ehviewer")).unwrap();

    let registered = manager
        .registry
        .obtain(gallery.clone(), Mode::Download)
        .unwrap();
    manager
        .release(Held {
            queen: registered,
            save_as_cbz: true,
        })
        .await;

    let stalled = manager.registry.obtain(gallery, Mode::Download).unwrap();
    let dead_rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let handle = dead_rt.handle().clone();
    dead_rt.shutdown_background();
    let _guard = handle.enter();
    let mut release_fut = std::pin::pin!(manager.release(Held {
        queen: stalled,
        save_as_cbz: false,
    }));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(matches!(
        std::future::Future::poll(release_fut.as_mut(), &mut cx),
        std::task::Poll::Ready(())
    ));
}
