use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_screens::env::Failure;
use ehviewer_screens::version_check::{Outcome, Progress};
use tokio::sync::Notify;

use super::super::tests::{FACTS, Notice, PATIENCE, ready, started, until};
use super::super::{
    Destination, DownloadsScreen, DrawerDestination, FavoritesFab, FavoritesScreen, HistoryScreen,
    Shell,
};
use super::{VersionCheckSnapshot, mark, notice, snapshot};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, download, start_listing};

const FINISHED: i32 = 3;
const FOUND: &str = "Newer versions found: 1 (of 1 checked)";
const MARK: &str = "A newer version is available";

#[test]
fn the_progress_is_a_text_and_a_fraction() {
    let catalog = Catalog::new(Locale::Base);
    let shown = |done, total| snapshot(catalog, Progress { done, total });
    assert_eq!(
        shown(25, 100),
        VersionCheckSnapshot {
            text: "Checking for newer versions: 25/100".to_owned(),
            fraction: 0.25
        }
    );
    assert_eq!(
        shown(0, 0),
        VersionCheckSnapshot {
            text: "Checking for newer versions: 0/0".to_owned(),
            fraction: 0.0
        }
    );
}

#[test]
fn the_end_says_what_was_found_or_why_it_failed() {
    let catalog = Catalog::new(Locale::Base);
    assert_eq!(
        notice(
            catalog,
            &Outcome::Found {
                newer: 0,
                checked: 7
            }
        ),
        "Newer versions found: 0 (of 7 checked)"
    );
    assert_eq!(
        notice(catalog, &Outcome::Failed(Failure::new("offline"))),
        "Could not check for newer versions: offline"
    );
}

#[test]
fn only_a_newer_version_has_a_mark() {
    let catalog = Catalog::new(Locale::Base);
    assert_eq!(mark(catalog, false), None);
    assert_eq!(
        mark(catalog, true).as_deref(),
        Some("A newer version is available")
    );
}

/// The services with one gallery that is downloaded, visited and a local
/// favorite, the site that answers about it until `held` is set, and the shell.
struct Rig {
    _runtime: tokio::runtime::Runtime,
    _server: Server,
    _root: tempfile::TempDir,
    held: Arc<AtomicBool>,
    shell: Arc<Shell>,
    notices: Receiver<Notice>,
}

impl Rig {
    fn new() -> Self {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let held = Arc::new(AtomicBool::new(false));
        let holding = Arc::clone(&held);
        let never = Arc::new(Notify::new());
        let server = runtime.block_on(Server::start(move |request| {
            if request.path() != "/api.php" {
                Reply::status(404, "")
            } else if holding.load(Ordering::SeqCst) {
                Reply::ok("").gated(Arc::clone(&never))
            } else {
                Reply::ok(r#"{"gmetadata":[{"gid":1,"current_gid":"9","current_key":"aa"}]}"#)
            }
        }));
        let root = tempfile::tempdir().unwrap();
        let services = Arc::new(start_listing(
            root.path(),
            &server.origin(),
            &[download(1, FINISHED)],
        ));
        let gallery = GalleryItemSummary {
            token: "0123456789".to_owned(),
            title: "gallery 1".to_owned(),
            ..GalleryItemSummary::sample(1)
        };
        services.data.record_history(&gallery).unwrap();
        services.data.add_local_favorites(&[gallery]).unwrap();
        let begun = Arc::clone(&services);
        let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, None));
        until(&shell, &notices, ready);
        Self {
            _runtime: runtime,
            _server: server,
            _root: root,
            held,
            shell,
            notices,
        }
    }

    fn open(&self, drawer: DrawerDestination) -> u64 {
        let shown: fn(&Destination) -> bool = match drawer {
            DrawerDestination::Downloads => |shown| matches!(shown, Destination::Downloads),
            DrawerDestination::History => |shown| matches!(shown, Destination::History),
            _ => |shown| matches!(shown, Destination::Favourites),
        };
        self.shell.select(drawer);
        let snapshot = until(&self.shell, &self.notices, |snapshot| {
            snapshot
                .stack
                .last()
                .is_some_and(|entry| shown(&entry.destination))
        });
        snapshot.stack.last().unwrap().id
    }

    /// What `read` gives once it gives something.
    fn awaited<T>(&self, read: impl Fn() -> Option<T>) -> T {
        loop {
            if let Some(value) = read() {
                return value;
            }
            self.notices.recv_timeout(PATIENCE).unwrap();
        }
    }
}

fn check_downloads(rig: &Rig) {
    let screen = DownloadsScreen::open(&rig.shell, rig.open(DrawerDestination::Downloads));
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| !shown.cards.is_empty()));
    assert_eq!(shown.cards[0].newer, None);
    assert_eq!(shown.menu.check_versions, "Check for newer versions");
    screen.check_versions();
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| shown.notice.is_some()));
    assert_eq!(shown.notice.as_deref(), Some(FOUND));
    assert_eq!(shown.cards[0].newer.as_deref(), Some(MARK));
    assert_eq!(shown.check, None);
}

fn check_history(rig: &Rig) {
    let screen = HistoryScreen::open(&rig.shell, rig.open(DrawerDestination::History));
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| !shown.items.is_empty()));
    assert_eq!(shown.items[0].newer.as_deref(), Some(MARK));
    assert_eq!(shown.check_versions, "Check for newer versions");
    screen.check_versions();
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| shown.notice.is_some()));
    assert_eq!(shown.notice.as_deref(), Some(FOUND));
}

fn check_favorites(rig: &Rig) {
    let screen = FavoritesScreen::open(&rig.shell, rig.open(DrawerDestination::Favourites));
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| !shown.items.is_empty()));
    assert_eq!(shown.items[0].item.newer.as_deref(), Some(MARK));
    assert_eq!(shown.check_versions, "Check for newer versions");
    assert_eq!(shown.fabs.last(), Some(&FavoritesFab::CheckVersions));
    screen.fab(FavoritesFab::CheckVersions);
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| shown.notice.is_some()));
    assert_eq!(shown.notice.as_deref(), Some(FOUND));
}

/// The progress of a check the site does not answer.
fn running() -> VersionCheckSnapshot {
    VersionCheckSnapshot {
        text: "Checking for newer versions: 0/1".to_owned(),
        fraction: 0.0,
    }
}

fn cancel_favorites(rig: &Rig) {
    let screen = FavoritesScreen::open(&rig.shell, rig.open(DrawerDestination::Favourites));
    rig.awaited(|| screen.snapshot(0).filter(|shown| !shown.items.is_empty()));
    screen.dismiss_notice();
    screen.fab(FavoritesFab::CheckVersions);
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| shown.check.is_some()));
    assert_eq!(shown.check, Some(running()));
    screen.cancel_version_check();
    let shown = screen.snapshot(0).unwrap();
    assert_eq!((shown.check, shown.notice), (None, None));
}

fn cancel_history(rig: &Rig) {
    let screen = HistoryScreen::open(&rig.shell, rig.open(DrawerDestination::History));
    screen.check_versions();
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| shown.check.is_some()));
    assert_eq!(shown.check, Some(running()));
    screen.cancel_version_check();
    assert_eq!(screen.snapshot(0).unwrap().check, None);
}

fn cancel_downloads(rig: &Rig) {
    let screen = DownloadsScreen::open(&rig.shell, rig.open(DrawerDestination::Downloads));
    rig.awaited(|| screen.snapshot(0).filter(|shown| !shown.cards.is_empty()));
    screen.check_versions();
    let shown = rig.awaited(|| screen.snapshot(0).filter(|shown| shown.check.is_some()));
    assert_eq!(shown.check, Some(running()));
    screen.cancel_version_check();
    assert_eq!(screen.snapshot(0).unwrap().check, None);
}

#[test]
fn each_list_screen_checks_marks_and_cancels() {
    let rig = Rig::new();
    check_downloads(&rig);
    check_history(&rig);
    check_favorites(&rig);
    // The site stops answering: each check shows its progress until it is
    // cancelled.
    rig.held.store(true, Ordering::SeqCst);
    cancel_favorites(&rig);
    cancel_history(&rig);
    cancel_downloads(&rig);
}
