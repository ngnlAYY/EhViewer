use ehviewer_domain::download::progress::DownloadProgressSnapshot;
use ehviewer_domain::download::{
    DownloadEntry, DownloadQueueError, DownloadQueuePlan, DownloadQueueSnapshot, DownloadState,
    DownloadStateChange,
};
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Config, Downloads, Gallery, Mode, Queen};
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

use super::commands::Completion;
use super::{Current, Held, Manager};
use crate::error::Error;
use crate::testing::{add, fixture, manager, summary};
use ehviewer_locks::Locked;

const GID: i64 = 7;

struct NoopLogger;

impl log::Log for NoopLogger {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let _ = record.args().to_string();
    }

    fn flush(&self) {}
}

static NOOP_LOGGER: NoopLogger = NoopLogger;

fn install_logger() {
    let _ = log::set_logger(&NOOP_LOGGER);
    log::set_max_level(log::LevelFilter::Trace);
}

fn waiting_plan(
    changes: Vec<DownloadStateChange>,
    start_gallery_id: Option<i64>,
    cancel_gallery_id: Option<i64>,
) -> DownloadQueuePlan {
    DownloadQueuePlan {
        snapshot: DownloadQueueSnapshot {
            entries: vec![DownloadEntry {
                gallery_id: GID,
                state: DownloadState::Waiting,
            }],
            waiting: vec![GID],
            current: None,
        },
        changes,
        start_gallery_id,
        cancel_gallery_id,
    }
}

#[tokio::test]
async fn complete_and_detach_reject_mismatched_plan_and_current_entry() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    manager.queue.lock().unwrap().current = Some(Current {
        gallery_id: GID,
        token: 1,
        task: None,
        held: None,
    });

    assert_eq!(
        manager.detach(999, false).unwrap_err().to_string(),
        Error::Queue(DownloadQueueError::FinishNotCurrent {
            gallery_id: 999,
            current: Some(GID),
        })
        .to_string()
    );
    assert_eq!(
        manager
            .queue
            .lock()
            .unwrap()
            .current
            .as_ref()
            .map(|c| c.gallery_id),
        Some(GID)
    );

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
        manager.complete(&plan, &completion),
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
        manager.complete(&finished_plan, &completion),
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
    let (manager, _services) = manager(&fixture);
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

#[test]
fn take_progress_updates_an_existing_item() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    manager.take_progress(
        GID,
        &DownloadProgressSnapshot {
            state: DownloadState::Waiting,
            speed_bytes_per_second: 0,
            remaining_milliseconds: 0,
            finished: 0,
            downloaded: 0,
            total: 1,
            page_counter: 0,
        },
    );
    assert_eq!(fixture.library.state(GID), DownloadState::Waiting);
}

#[tokio::test]
async fn apply_defers_a_failed_persist_and_returns_it_after_emitting_events() {
    install_logger();
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    fixture.library.lists().get_mut(GID).unwrap().label = Some("missing-label".to_owned());
    let mut events = fixture.library.subscribe();
    let plan = DownloadQueuePlan {
        snapshot: DownloadQueueSnapshot {
            entries: vec![DownloadEntry {
                gallery_id: GID,
                state: DownloadState::Waiting,
            }],
            waiting: vec![GID],
            current: None,
        },
        changes: vec![DownloadStateChange {
            gallery_id: GID,
            previous: DownloadState::None,
            current: DownloadState::Waiting,
        }],
        start_gallery_id: None,
        cancel_gallery_id: None,
    };
    assert!(matches!(
        manager.apply(plan, None).await,
        Err(Error::Storage(_))
    ));
    assert!(events.try_recv().is_ok());
}

#[tokio::test]
async fn start_propagates_unreadable_settings() {
    install_logger();
    let fixture = fixture(&[]);
    let item = add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    fixture.library.preferences_mut(|preferences| {
        preferences.set(
            ehviewer_domain::settings::catalog::SAVE_AS_CBZ
                .key
                .to_owned(),
            ehviewer_preferences::preferences::Value::String("bad".to_owned()),
        );
    });
    assert!(matches!(
        manager.start_download(&item.summary(), None).await,
        Err(Error::Setting(_))
    ));
    // The run that could not begin fails and leaves the queue.
    yield_until(|| manager.is_idle()).await;
    assert_eq!(fixture.library.state(GID), DownloadState::Failed);
    assert!(matches!(
        manager
            .apply(waiting_plan(Vec::new(), Some(GID), None), None)
            .await,
        Err(Error::Setting(_))
    ));
}

#[tokio::test]
async fn apply_maps_blocking_join_errors() {
    install_logger();
    let dead = fixture(&[]);
    add(&dead.library, GID, "Title", 1);
    let (manager, _services) = manager(&dead);
    let dead_rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let handle = dead_rt.handle().clone();
    dead_rt.shutdown_background();
    let guard = handle.enter();
    let changes = vec![DownloadStateChange {
        gallery_id: GID,
        previous: DownloadState::None,
        current: DownloadState::Waiting,
    }];
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let mut fut = std::pin::pin!(manager.apply(waiting_plan(changes, Some(GID), None), None));
    assert!(matches!(
        std::future::Future::poll(fut.as_mut(), &mut cx),
        std::task::Poll::Ready(Err(Error::Io(err))) if err.kind() == std::io::ErrorKind::Interrupted
    ));
    let mut start_fut =
        std::pin::pin!(manager.apply(waiting_plan(Vec::new(), Some(GID), None), None));
    assert!(matches!(
        std::future::Future::poll(start_fut.as_mut(), &mut cx),
        std::task::Poll::Ready(Err(Error::Io(err))) if err.kind() == std::io::ErrorKind::Interrupted
    ));
    drop(guard);
}

#[tokio::test]
async fn apply_settles_when_queen_cannot_be_obtained() {
    install_logger();
    let held = fixture(&[]);
    add(&held.library, GID, "Title", 1);
    let (manager, _services) = manager(&held);
    let _reader = manager
        .registry
        .obtain(
            Gallery {
                summary: summary(GID, "Title"),
                tag_groups: None,
            },
            Mode::Download,
        )
        .unwrap();
    assert!(
        manager
            .apply(waiting_plan(Vec::new(), Some(GID), None), None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn release_logs_unregistered_queen_and_corrupt_archive_cleanup_errors() {
    install_logger();
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, services) = manager(&fixture);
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

/// Yields until `done`, failing rather than hanging when it never is.
async fn yield_until(done: impl Fn() -> bool) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while !done() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("reached");
}

/// Puts a pending stop of `GID` in place and returns what ends it.
fn pending_stop(manager: &Manager) -> watch::Sender<()> {
    let (ended, stop) = watch::channel(());
    manager.queue.locked().stopping.insert(GID, stop);
    ended
}

#[tokio::test]
async fn a_deferred_start_waits_for_a_stop_registered_after_the_one_it_awaited() {
    let fixture = fixture(&[]);
    let item = add(&fixture.library, GID, "Title", 1);
    let directory = Downloads::directory(fixture.library.as_ref(), &item.summary(), true)
        .unwrap()
        .unwrap();
    // An unreadable archive ends the run without a request once it begins.
    directory
        .write_file(&format!("{GID}.cbz"), b"corrupt")
        .unwrap();
    let (manager, _services) = manager(&fixture);
    let first = pending_stop(&manager);

    let gate = manager.gate.lock().await;
    let mut plan = waiting_plan(
        vec![DownloadStateChange {
            gallery_id: GID,
            previous: DownloadState::None,
            current: DownloadState::Downloading,
        }],
        Some(GID),
        None,
    );
    plan.snapshot.waiting = Vec::new();
    manager.apply(plan, None).await.unwrap();
    drop(first);
    let second = pending_stop(&manager);
    drop(gate);

    // The run either takes up the second stop or begins despite it.
    yield_until(|| second.receiver_count() == 2 || manager.expected(1).is_none()).await;
    assert_eq!(manager.expected(1), Some(GID));
    drop(second);
    yield_until(|| manager.expected(1).is_none()).await;
}

#[tokio::test]
async fn a_conditional_delete_asks_again_once_the_queen_has_stopped() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    let pending = pending_stop(&manager);
    // Nothing to do: the pending stop is not waited for.
    assert!(
        !manager
            .delete_download_if(GID, true, || false)
            .await
            .unwrap()
    );

    let wanted = Arc::new(AtomicBool::new(true));
    let asked = Arc::clone(&wanted);
    let deleter = Arc::clone(&manager);
    let deleting = tokio::spawn(async move {
        deleter
            .delete_download_if(GID, true, move || asked.load(Ordering::SeqCst))
            .await
    });
    yield_until(|| pending.receiver_count() == 2).await;
    wanted.store(false, Ordering::SeqCst);
    drop(pending);
    assert!(!deleting.await.unwrap().unwrap());
    assert!(fixture.library.contains(GID));

    assert!(
        manager
            .delete_download_if(GID, true, || true)
            .await
            .unwrap()
    );
    assert!(!fixture.library.contains(GID));
}

#[tokio::test]
async fn a_pending_stop_counts_only_while_its_gallery_is_listed() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    let pending = pending_stop(&manager);
    assert!(manager.is_stopping());

    // Nothing reports the end of the stop of an unlisted gallery, so nothing
    // may be held back for it, though its directory is still waited for.
    fixture.library.remove(&[GID]).unwrap();
    assert!(!manager.is_stopping());
    assert!(manager.stopping(GID).is_some());
    drop(pending);
}

#[tokio::test]
async fn a_cleanup_waits_for_a_pending_stop_of_its_gallery() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, services) = manager(&fixture);
    let mut gallery = Gallery {
        summary: summary(GID, "Title"),
        tag_groups: None,
    };
    gallery.summary.page_count = 1;
    let directory = Downloads::directory(fixture.library.as_ref(), &gallery.summary, true)
        .unwrap()
        .unwrap();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("00000001.jpg", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"page").unwrap();
    directory
        .write_file(&format!("{GID}.cbz"), zip.finish().unwrap().get_ref())
        .unwrap();
    directory.write_file("00000001.jpg", b"page").unwrap();
    let queen = Queen::new(services, Config::new(GallerySite::Public).fixed(), gallery);
    queen.stop(false).await;

    let pending = pending_stop(&manager);
    manager.clean_when_stopped(Held {
        queen,
        save_as_cbz: true,
    });
    // The cleanup either takes up the pending stop or removes the page.
    let paged = || directory.exists("00000001.jpg").unwrap();
    yield_until(|| pending.receiver_count() == 2 || !paged()).await;
    assert!(paged());
    drop(pending);
    yield_until(|| !paged()).await;
}

#[tokio::test]
async fn a_cleanup_of_an_archived_gallery_follows_what_changes_its_directory() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    let mut gallery = Gallery {
        summary: summary(GID, "Title"),
        tag_groups: None,
    };
    gallery.summary.page_count = 1;
    let directory = Downloads::directory(fixture.library.as_ref(), &gallery.summary, true)
        .unwrap()
        .unwrap();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("00000001.jpg", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"page").unwrap();
    directory
        .write_file(&format!("{GID}.cbz"), zip.finish().unwrap().get_ref())
        .unwrap();
    directory.write_file("00000001.jpg", b"page").unwrap();

    let pending = pending_stop(&manager);
    manager.clean_archived(gallery, true);
    let paged = || directory.exists("00000001.jpg").unwrap();
    tokio::task::yield_now().await;
    assert!(paged());
    assert!(manager.stopping(GID).is_some());
    drop(pending);
    yield_until(|| !paged()).await;
}

#[tokio::test]
async fn only_the_running_download_marks_a_writer() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    manager.queue.locked().current = Some(Current {
        gallery_id: GID,
        token: 1,
        task: None,
        held: None,
    });
    assert!(manager.writing(2).is_none());
    assert!(manager.stopping(GID).is_none());
    let writing = manager.writing(1).unwrap();
    assert!(manager.stopping(GID).is_some());
    drop(writing);
    assert!(manager.stopping(GID).is_none());
}

#[tokio::test]
async fn a_manager_is_not_idle_while_the_end_of_a_run_is_stored() {
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    fixture.library.lists().get_mut(GID).unwrap().state = DownloadState::Downloading;
    manager.queue.locked().current = Some(Current {
        gallery_id: GID,
        token: 1,
        task: None,
        held: None,
    });
    let (release, released) = std::sync::mpsc::channel::<()>();
    let (held, holding) = std::sync::mpsc::channel();
    let library = Arc::clone(&fixture.library);
    let holder = std::thread::spawn(move || {
        library.write(|_| {
            held.send(()).unwrap();
            let _ = released.recv();
            Ok(())
        })
    });
    holding.recv().unwrap();
    let stopping = tokio::spawn({
        let manager = Arc::clone(&manager);
        async move { manager.stop_all().await }
    });
    yield_until(|| manager.queue.locked().current.is_none()).await;
    assert!(!manager.is_idle());
    release.send(()).unwrap();
    holder.join().unwrap().unwrap();
    stopping.await.unwrap().unwrap();
    assert!(manager.is_idle());
}

#[tokio::test]
async fn an_end_that_cannot_be_stored_still_leaves_the_queue() {
    install_logger();
    let fixture = fixture(&[]);
    add(&fixture.library, GID, "Title", 1);
    let (manager, _services) = manager(&fixture);
    {
        let mut lists = fixture.library.lists();
        let item = lists.get_mut(GID).unwrap();
        item.state = DownloadState::Downloading;
        item.label = Some("missing-label".to_owned());
    }
    manager.queue.locked().current = Some(Current {
        gallery_id: GID,
        token: 1,
        task: None,
        held: None,
    });
    manager.end(1, 3, 3, 3, false).await;
    assert!(manager.is_idle());
}
