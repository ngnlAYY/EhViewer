use std::fs;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use ehviewer_data::Error;
use ehviewer_data::versions::Versions;
use ehviewer_domain::gallery_versions::{VersionFact, VersionKey};
use ehviewer_download::Event;
use ehviewer_engine::VersionSink;
use ehviewer_net::gallery::GallerySite;
use ehviewer_storage::downloads::DownloadInfo;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::unbounded_channel;

use super::Replacements;
use crate::services::Services;
use crate::services::testing::{
    Reply, Server, closed_origin, desktop, download, layout, start_at, start_listing,
};
use crate::services::{Environment, Host};

/// The stored codes of the states a row can have after a start.
const IDLE: i32 = 0;
const FINISHED: i32 = 3;
const FAILED: i32 = 4;

/// A download whose directory is named after it.
fn row(gid: i64, state: i32) -> DownloadInfo {
    DownloadInfo {
        dirname: Some(format!("{gid}-gallery")),
        ..download(gid, state)
    }
}

/// Services listing `rows`, and a [`Replacements`] with a store of its own, so
/// that nothing but the test acts on its wishes.
struct Rig {
    services: Services,
    versions: Versions,
    replacements: Arc<Replacements>,
    store: PathBuf,
    root: tempfile::TempDir,
}

fn rig(rows: &[DownloadInfo]) -> Rig {
    let root = tempfile::tempdir().unwrap();
    let services = start_listing(root.path(), &closed_origin(), rows);
    let store = root.path().join("own.preferences_pb");
    let versions = Versions::new(&store);
    let replacements = Replacements::new(Arc::clone(&services.downloads), versions.clone());
    Rig {
        services,
        versions,
        replacements,
        store,
        root,
    }
}

impl Rig {
    fn block<T>(&self, work: impl Future<Output = T>) -> T {
        self.services.handle().block_on(work)
    }

    /// A wish about the download of `earlier` that is listed now.
    fn wish(&self, earlier: i64, newer: i64) {
        let added = self.added(earlier);
        self.versions.set_wish(earlier, newer, added).unwrap();
    }

    fn added(&self, gid: i64) -> i64 {
        let library = self.services.downloads.library();
        library.with_item(gid, |item| item.time).unwrap_or_default()
    }

    /// The wishes without the times of their downloads.
    fn wishes(&self) -> Vec<(i64, i64)> {
        let wishes = self.versions.wishes().into_iter();
        wishes.map(|wish| (wish.0, wish.1)).collect()
    }

    fn settle(&self) {
        self.block(self.replacements.settle(|_| true));
    }

    fn listed(&self) -> Vec<i64> {
        let mut listed: Vec<i64> = self
            .services
            .downloads
            .library()
            .items()
            .iter()
            .map(ehviewer_download::Item::gid)
            .collect();
        listed.sort_unstable();
        listed
    }

    fn directory(&self, gid: i64) -> PathBuf {
        environment(self.root.path())
            .downloads
            .join(format!("{gid}-gallery"))
    }

    fn event(&self, gid: i64, of: fn(Arc<ehviewer_download::Item>) -> Event) -> Event {
        let item = self.services.downloads.library().item(gid).unwrap();
        of(Arc::new(item))
    }
}

fn environment(root: &Path) -> Environment {
    desktop(root, &closed_origin()).environment().clone()
}

#[test]
fn a_finished_newer_download_takes_the_earlier_one_and_its_files_with_it() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED)]);
    assert!(rig.directory(1).is_dir());
    assert_eq!(
        rig.block(rig.replacements.answer(1, 2, true)).map_err(drop),
        Ok(())
    );
    assert_eq!(rig.listed(), [2]);
    assert!(!rig.directory(1).exists());
    assert!(rig.directory(2).is_dir());
    assert_eq!(rig.versions.wishes(), []);
    rig.settle();
    assert_eq!(rig.listed(), [2]);
}

#[test]
fn a_newer_download_that_may_still_finish_keeps_the_wish() {
    // A restart turns the waiting download into an idle one.
    let rig = rig(&[row(1, FINISHED), row(2, 1), row(3, IDLE), row(4, FINISHED)]);
    rig.wish(1, 2);
    rig.wish(4, 3);
    rig.settle();
    rig.settle();
    assert_eq!(rig.listed(), [1, 2, 3, 4]);
    assert_eq!(rig.wishes(), [(1, 2), (4, 3)]);
}

#[test]
fn a_newer_download_that_failed_or_left_the_list_drops_the_wish() {
    let rig = rig(&[row(1, FINISHED), row(2, FAILED), row(3, FINISHED)]);
    rig.wish(1, 2);
    rig.wish(3, 9);
    rig.settle();
    assert_eq!(rig.listed(), [1, 2, 3]);
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_wish_about_a_download_that_is_gone_is_dropped() {
    let rig = rig(&[row(2, IDLE)]);
    rig.wish(1, 2);
    rig.settle();
    assert_eq!(rig.versions.wishes(), []);
    assert_eq!(rig.listed(), [2]);
}

#[test]
fn every_earlier_version_of_one_newer_gallery_goes() {
    let rig = rig(&[row(1, FINISHED), row(2, IDLE), row(3, FINISHED)]);
    rig.wish(1, 3);
    rig.wish(2, 3);
    rig.settle();
    assert_eq!(rig.listed(), [3]);
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_middle_version_replaced_before_it_finished_keeps_the_first() {
    let rig = rig(&[row(1, FINISHED), row(2, IDLE), row(3, FINISHED)]);
    rig.wish(1, 2);
    rig.wish(2, 3);
    let removed = rig.event(2, Event::Removed);
    rig.settle();
    assert_eq!(rig.listed(), [1, 3]);
    assert_eq!(rig.wishes(), [(1, 2)]);
    rig.block(rig.replacements.observe(&removed));
    assert_eq!(rig.listed(), [1, 3]);
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_chain_that_finished_goes_oldest_first() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED), row(3, FINISHED)]);
    rig.wish(1, 2);
    rig.wish(2, 3);
    rig.settle();
    assert_eq!(rig.listed(), [3]);
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_withdrawn_wish_deletes_nothing() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED), row(3, IDLE)]);
    rig.wish(1, 3);
    rig.block(rig.replacements.answer(1, 3, false)).unwrap();
    assert_eq!(rig.versions.wishes(), []);

    // Withdrawn while a pass that already saw the wish waits for its turn.
    rig.wish(1, 2);
    rig.block(async {
        let gate = rig.replacements.gate.lock().await;
        let mut pass = pin!(rig.replacements.settle(|_| true));
        let mut context = Context::from_waker(Waker::noop());
        assert_eq!(pass.as_mut().poll(&mut context), Poll::Pending);
        rig.versions.clear_wish(1).unwrap();
        drop(gate);
        pass.await;
    });
    assert_eq!(rig.listed(), [1, 2, 3]);
}

#[test]
fn a_deletion_is_asked_again_about_both_downloads() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED), row(3, IDLE)]);
    let added = rig.added(1);
    assert!(rig.replacements.still_replaces((1, 2, added)));
    // The newer download is not finished.
    assert!(!rig.replacements.still_replaces((1, 3, added)));
    add_again(&rig, 1);
    assert!(!rig.replacements.still_replaces((1, 2, added)));
}

#[test]
fn a_newer_download_removed_before_the_deletion_keeps_the_earlier_one() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED)]);
    rig.wish(1, 2);
    // With its one blocking thread held, no removal gets past its first step.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let holder = tokio::task::spawn_blocking(move || held.recv());
        let mut context = Context::from_waker(Waker::noop());
        let mut removal = pin!(rig.services.downloads.delete_range(&[2]));
        // Holds the manager's gate, with download 2 still listed.
        assert!(removal.as_mut().poll(&mut context).is_pending());
        let mut pass = pin!(rig.replacements.settle(|_| true));
        assert!(pass.as_mut().poll(&mut context).is_pending());
        release.send(()).unwrap();
        holder.await.unwrap().unwrap();
        removal.await.unwrap();
        pass.await;
    });
    assert_eq!(rig.listed(), [1]);
    assert!(rig.directory(1).is_dir());
}

#[test]
fn a_download_put_back_before_its_removal_is_read_is_not_deleted() {
    let rows = [row(1, FINISHED), row(2, FINISHED)];
    let rig = rig(&rows);
    rig.wish(1, 2);
    rig.block(rig.services.downloads.delete_range(&[1]))
        .unwrap();
    // As a backup import does: the download comes back with its time.
    let library = rig.services.downloads.library();
    library
        .adopt_imported(Vec::new(), vec![rows[0].clone()])
        .unwrap();
    rig.settle();
    assert_eq!(rig.listed(), [1, 2]);
    assert!(rig.directory(1).is_dir());
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_wish_about_a_gallery_that_is_not_listed_is_not_stored() {
    let rig = rig(&[row(2, FINISHED)]);
    rig.versions.set_wish(1, 3, 0).unwrap();
    rig.block(rig.replacements.answer(1, 2, true)).unwrap();
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_finished_download_settles_the_wishes_that_name_it() {
    let rig = rig(&[
        row(1, FINISHED),
        row(2, FINISHED),
        row(3, FINISHED),
        row(4, FINISHED),
    ]);
    rig.wish(1, 3);
    rig.wish(2, 4);
    let progress = rig.event(3, Event::Progress);
    rig.block(rig.replacements.observe(&progress));
    assert_eq!(rig.listed(), [1, 2, 3, 4]);
    let finished = rig.event(3, Event::Finished);
    rig.block(rig.replacements.observe(&finished));
    assert_eq!(rig.listed(), [2, 3, 4]);
    assert_eq!(rig.wishes(), [(2, 4)]);
}

#[test]
fn removing_a_download_withdraws_the_wish_to_delete_it() {
    let rig = rig(&[row(1, FINISHED), row(2, IDLE)]);
    rig.wish(1, 2);
    // Listed again by the time the removal is seen.
    let removed = add_again(&rig, 1);
    rig.block(rig.replacements.observe(&removed));
    assert_eq!(rig.versions.wishes(), []);
    assert_eq!(rig.listed(), [1, 2]);
}

/// Removes download `gid`, keeping its files, and adds it again; returns the
/// event of the removal.
fn add_again(rig: &Rig, gid: i64) -> Event {
    let removed = rig.event(gid, Event::Removed);
    let item = rig.services.downloads.library().item(gid).unwrap();
    rig.block(rig.services.downloads.delete_range(&[gid]))
        .unwrap();
    rig.block(rig.services.downloads.start_download(&item.summary(), None))
        .unwrap();
    removed
}

#[test]
fn a_download_added_again_before_its_removal_is_read_is_not_deleted() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED)]);
    rig.wish(1, 2);
    // The events of both commands are still unread.
    add_again(&rig, 1);
    rig.settle();
    assert_eq!(rig.listed(), [1, 2]);
    assert!(rig.directory(1).is_dir());
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_download_added_again_keeps_its_files_when_its_removal_is_never_read() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED)]);
    rig.wish(1, 2);
    add_again(&rig, 1);
    // As after a restart of the process: no removal is left to be read.
    let restarted = Replacements::new(Arc::clone(&rig.services.downloads), rig.versions.clone());
    rig.block(restarted.settle(|_| true));
    assert_eq!(rig.listed(), [1, 2]);
    assert!(rig.directory(1).is_dir());
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_removal_read_after_a_new_answer_does_not_withdraw_it() {
    let rig = rig(&[row(1, FINISHED), row(2, IDLE)]);
    let removed = add_again(&rig, 1);
    rig.block(rig.replacements.answer(1, 2, true)).unwrap();
    rig.block(rig.replacements.observe(&removed));
    assert_eq!(rig.wishes(), [(1, 2)]);
}

#[test]
fn the_wishes_wait_for_the_list_and_then_follow_the_events() {
    let rig = rig(&[
        row(1, FINISHED),
        row(2, FINISHED),
        row(3, FINISHED),
        row(4, IDLE),
    ]);
    rig.wish(1, 2);
    rig.wish(3, 4);
    let removed = add_again(&rig, 3);
    let (events, received) = unbounded_channel();
    events.send(removed).unwrap();
    drop(events);
    let library = Arc::clone(rig.services.downloads.library());
    rig.block(rig.replacements.follow(
        async move { assert!(library.contains(1), "settled before the list was ready") },
        received,
    ));
    assert_eq!(rig.listed(), [2, 3, 4]);
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_download_that_cannot_be_deleted_keeps_its_wish() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED)]);
    // A file where the directory belongs cannot be removed as one.
    fs::remove_dir_all(rig.directory(1)).unwrap();
    fs::write(rig.directory(1), b"file").unwrap();
    rig.wish(1, 2);
    rig.settle();
    assert_eq!(rig.wishes(), [(1, 2)]);
    // The row went before the files, so the next look forgets the wish.
    rig.settle();
    assert_eq!(rig.versions.wishes(), []);
}

/// Has every write of the store at `path` fail: a directory that is not empty
/// cannot be replaced by a file.
fn refuse_writes(path: &Path) {
    let _ = fs::remove_file(path);
    fs::create_dir_all(path.join("occupied")).unwrap();
}

#[test]
fn a_wish_that_cannot_be_stored_deletes_nothing() {
    let rig = rig(&[row(1, FINISHED), row(2, FINISHED)]);
    assert_eq!(rig.versions.wishes(), []);
    refuse_writes(&rig.store);
    let answer = rig.block(rig.replacements.answer(1, 2, true));
    assert!(matches!(answer, Err(Error::Preferences(_))), "{answer:?}");
    rig.settle();
    assert_eq!(rig.listed(), [1, 2]);
    assert_eq!(rig.versions.wishes(), []);
}

#[test]
fn a_withdrawal_that_cannot_be_written_holds_and_is_written_later() {
    let rig = rig(&[row(1, FINISHED), row(2, IDLE)]);
    rig.wish(1, 2);
    refuse_writes(&rig.store);
    let answer = rig.block(rig.replacements.answer(1, 2, false));
    assert!(matches!(answer, Err(Error::Preferences(_))), "{answer:?}");
    assert_eq!(rig.versions.wishes(), []);
    // A look that cannot write either only logs it.
    rig.settle();
    fs::remove_dir_all(&rig.store).unwrap();
    rig.settle();
    assert_eq!(Versions::new(&rig.store).wishes(), []);
    assert!(rig.store.is_file());
}

/// Waits for what a task of the services does.
fn until(services: &Services, done: impl Fn() -> bool) {
    services.handle().block_on(async {
        tokio::time::timeout(Duration::from_secs(60), async {
            while !done() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the services did not get there");
    });
}

#[test]
fn the_services_carry_out_stored_wishes_at_start_and_on_events() {
    let root = tempfile::tempdir().unwrap();
    let rows = [
        row(1, FINISHED),
        row(2, FINISHED),
        row(3, FINISHED),
        row(4, IDLE),
    ];
    drop(start_listing(root.path(), &closed_origin(), &rows));
    Versions::new(layout(root.path()).versions)
        .set_wish(1, 2, rows[0].download.time)
        .unwrap();
    let services = start_at(root.path(), &closed_origin()).unwrap();
    until(&services, || services.versions.wishes().is_empty());
    assert!(!services.downloads.library().contains(1));

    let added = rows[2].download.time;
    services.versions.set_wish(3, 4, added).unwrap();
    services
        .handle()
        .block_on(services.downloads.delete_download(4, false))
        .unwrap();
    until(&services, || services.versions.wishes().is_empty());
    assert!(services.downloads.library().contains(3));
}

#[test]
fn what_the_engine_learns_reaches_the_store_and_is_flushed() {
    let server_runtime = Runtime::new().unwrap();
    let server = server_runtime.block_on(Server::start(|_| {
        Reply::ok(r#"{"gmetadata":[{"gid":5,"current_gid":"6","current_key":"aa28f4a72a"}]}"#)
    }));
    let root = tempfile::tempdir().unwrap();
    let services = start_listing(root.path(), &server.origin(), &[]);
    let asked = [VersionKey {
        gallery_id: 5,
        token: "0123456789".to_owned(),
    }];
    services
        .handle()
        .block_on(services.engine.versions(GallerySite::Public, &asked))
        .unwrap();
    let newest = VersionKey {
        gallery_id: 6,
        token: "aa28f4a72a".to_owned(),
    };
    assert_eq!(services.versions.newer(&[5])[&5], newest);
    services
        .versions
        .learned(&[VersionFact::Latest { gallery_id: 5 }]);
    services.flush();
    let path = layout(root.path()).versions;
    assert!(path.is_file());
    assert!(Versions::new(path).newer(&[5]).is_empty());

    // A store that cannot be written is only logged.
    refuse_writes(&layout(root.path()).versions);
    services.versions.learned(&[VersionFact::Replaced {
        gallery_id: 5,
        newest,
    }]);
    services.flush();
}
