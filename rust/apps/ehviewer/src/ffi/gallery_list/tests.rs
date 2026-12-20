use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use super::super::images::{DecodedImage, ImageFailure, ImageListener, ThumbnailKey};
use super::super::tests::{FACTS, Notice, signed_in, started, until};
use super::super::{Destination, DrawerDestination, Phase, Shell, ShellSnapshot};
use super::{GalleryAction, GalleryList, GalleryListSnapshot, ListBody, ListDialog, ListFab};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};
use ehviewer_http::Route;
use ehviewer_reader::picture::{Content, Format, Frame, Image, Residency};

const LIST: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_list.html");
const PAGE: &[u8] = include_bytes!("../../../../../test_data/reader/page.png");

pub(in crate::ffi) struct Rig {
    pub shell: Arc<Shell>,
    pub notices: Receiver<Notice>,
    pub server: Server,
    _runtime: tokio::runtime::Runtime,
    pub services: Arc<Services>,
    _root: tempfile::TempDir,
}

/// A shell over services whose site is a loopback server.
pub(super) fn rig(thumb: impl Fn() -> Reply + Send + Sync + 'static) -> Rig {
    rig_listing(|| Reply::ok(LIST.replace("ir irr", "ir")), thumb)
}

/// A shell whose site lists with `listing` and serves images with `thumb`.
fn rig_listing(
    listing: impl Fn() -> Reply + Send + Sync + 'static,
    thumb: impl Fn() -> Reply + Send + Sync + 'static,
) -> Rig {
    rig_site(None, move |target| {
        if target.starts_with("/?") || target == "/" || target.starts_with("/toplist.php") {
            listing()
        } else {
            thumb()
        }
    })
}

/// A shell over a site that answers every request target with `site`, and
/// the stack `restored` when there is one.
pub(in crate::ffi) fn rig_site(
    restored: Option<ehviewer_screens::navigator::SavedStack>,
    site: impl Fn(&str) -> Reply + Send + Sync + 'static,
) -> Rig {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(site));
    let root = tempfile::tempdir().unwrap();
    let mut routed = routes(&server.origin());
    routed.push(Route {
        host: "ehgt.org".to_owned(),
        origin: server.origin(),
    });
    let services = Services::start(&Desktop::new(root.path()).with_routes(routed)).unwrap();
    services.wait_for_background();
    signed_in(&services);
    let services = Arc::new(services);
    let begun = Arc::clone(&services);
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, restored));
    Rig {
        shell,
        notices,
        server,
        _runtime: runtime,
        services,
        _root: root,
    }
}

pub(in crate::ffi) fn page_ok() -> Reply {
    Reply::ok(PAGE)
}

/// The entry on top of the stack once the shell shows it.
fn top(rig: &Rig) -> (ShellSnapshot, u64) {
    let snapshot = until(&rig.shell, &rig.notices, |snapshot| {
        snapshot.phase == Phase::Ready && !snapshot.stack.is_empty()
    });
    let entry = snapshot.stack.last().unwrap().id;
    (snapshot, entry)
}

fn shown(
    rig: &Rig,
    list: &GalleryList,
    done: impl Fn(&GalleryListSnapshot) -> bool,
) -> GalleryListSnapshot {
    loop {
        if let Some(snapshot) = list.snapshot()
            && done(&snapshot)
        {
            return snapshot;
        }
        rig.notices.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}

fn loaded(rig: &Rig) -> (Arc<GalleryList>, GalleryListSnapshot) {
    let (_, entry) = top(rig);
    let list = GalleryList::open(&rig.shell, entry);
    let snapshot = shown(rig, &list, |snapshot| snapshot.body == ListBody::Rows);
    (list, snapshot)
}

#[test]
fn the_home_list_shows_its_galleries_with_display_ready_texts() {
    let rig = rig(page_ok);
    let (_, snapshot) = loaded(&rig);
    assert_eq!(snapshot.title, "EhViewer");
    assert_eq!(snapshot.search_hint, "Search E-Hentai");
    assert!(!snapshot.layout.grid);
    assert_eq!(snapshot.layout.thumb_columns, 3);
    assert!(snapshot.layout.wide_columns);
    assert_ne!(snapshot.items, [] as [_; 0]);
    let first = &snapshot.items[0];
    assert_eq!(first.gid, 123_456);
    assert_ne!(first.title, "");
    assert_eq!(first.badge.label, first.badge.label.to_uppercase());
    assert_eq!(first.thumbnail.gid, first.gid);
    assert_eq!(
        first.pages.as_deref().map(|pages| pages.ends_with('P')),
        first.badge_pages.as_ref().map(|_| true)
    );
    assert_eq!(snapshot.fabs.len(), 4);
    assert!(snapshot.toplists.is_none());
    assert_eq!(snapshot.actions.sheet, None);
    assert!(rig.server.targets().contains(&"/?f_cats=767".to_owned()));
}

#[test]
fn a_list_the_site_refuses_shows_the_failure() {
    let rig = rig_listing(|| Reply::status(500, ""), page_ok);
    let (_, entry) = top(&rig);
    let list = GalleryList::open(&rig.shell, entry);
    let snapshot = shown(&rig, &list, |snapshot| {
        matches!(snapshot.body, ListBody::Failed { .. })
    });
    assert_eq!(snapshot.items, [] as [_; 0]);
    assert_eq!(snapshot.footer, super::ListFooter::Nothing);
}

#[test]
fn a_handle_of_another_entry_has_no_snapshot() {
    let rig = rig(page_ok);
    let (_, entry) = top(&rig);
    assert!(
        GalleryList::open(&rig.shell, entry + 100)
            .snapshot()
            .is_none()
    );
    assert_eq!(
        GalleryList::open(&rig.shell, entry + 100).prefetch(0),
        [] as [_; 0]
    );
}

#[test]
fn the_grid_choice_is_stored_and_shown() {
    let rig = rig(page_ok);
    let (list, _) = loaded(&rig);
    list.set_grid(true);
    assert!(list.snapshot().unwrap().layout.grid);
    assert_eq!(
        rig.services.settings.read().unwrap().get("list_mode_2"),
        Some(&ehviewer_preferences::preferences::Value::Integer(1))
    );
    list.set_grid(false);
    assert!(!list.snapshot().unwrap().layout.grid);
}

#[test]
fn the_neighbours_of_a_shown_gallery_are_prefetched() {
    let rig = rig(page_ok);
    let (list, snapshot) = loaded(&rig);
    let keys = list.prefetch(0);
    assert_eq!(keys.len(), snapshot.items.len());
    assert_eq!(list.prefetch(u32::MAX), [] as [_; 0]);
    assert_eq!(
        list.prefetch(u32::try_from(snapshot.items.len()).unwrap()),
        [] as [_; 0]
    );
    list.item_shown(0);
}

#[test]
fn a_tap_opens_the_detail_and_a_long_press_the_action_menu() {
    let rig = rig(page_ok);
    let (list, snapshot) = loaded(&rig);
    list.long_press(0);
    let menu = list.snapshot().unwrap().actions.sheet;
    let Some(super::ActionSheet::Menu { title, rows }) = menu else {
        panic!("the menu is not open");
    };
    assert_eq!(title, snapshot.items[0].title);
    let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["Read", "Download", "Remove from favourites"]);
    assert_eq!(rows[0].action, GalleryAction::Read);
    list.dismiss_sheet();
    assert_eq!(list.snapshot().unwrap().actions.sheet, None);
    list.dismiss_notice();

    list.open_item(0);
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 2);
    assert!(matches!(
        after.stack[1].destination,
        Destination::GalleryDetail { gid: 123_456, .. }
    ));
}

#[test]
fn a_failed_action_shows_its_notice_until_it_is_dismissed() {
    let rig = rig(page_ok);
    let (list, _) = loaded(&rig);
    list.long_press(0);
    list.pick_action(GalleryAction::Unfavorite);
    let shown = shown(&rig, &list, |snapshot| snapshot.actions.notice.is_some());
    assert_ne!(shown.actions.notice.unwrap(), "");
    list.dismiss_notice();
    assert_eq!(list.snapshot().unwrap().actions.notice, None);
}

#[test]
fn the_pull_and_the_retry_reload_the_list() {
    let rig = rig(page_ok);
    let (list, _) = loaded(&rig);
    let before = rig.server.targets().len();
    list.pull();
    list.fab(ListFab::Refresh);
    list.retry();
    list.set_fabs_hidden(true);
    list.set_fabs_expanded(true);
    let snapshot = list.snapshot().unwrap();
    assert!(snapshot.fabs_hidden && snapshot.fabs_expanded);
    while rig.server.targets().len() == before {
        rig.notices.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}

#[test]
fn back_collapses_the_open_action_buttons_and_then_leaves_to_the_system() {
    let rig = rig(page_ok);
    let (list, _) = loaded(&rig);
    list.set_fabs_expanded(true);
    let snapshot = until(&rig.shell, &rig.notices, |snapshot| {
        snapshot.application.back_enabled
    });
    assert!(snapshot.application.back_enabled);
    assert!(rig.shell.back());
    assert!(!list.snapshot().unwrap().fabs_expanded);
    assert!(!rig.shell.back());
}

#[test]
fn answers_to_a_sheet_that_is_not_open_change_nothing() {
    let rig = rig(page_ok);
    let (list, before) = loaded(&rig);
    for action in [
        GalleryAction::Read,
        GalleryAction::Download,
        GalleryAction::DeleteDownload,
        GalleryAction::Favorite,
        GalleryAction::Unfavorite,
        GalleryAction::Move,
    ] {
        list.pick_action(action);
    }
    list.pick_download_label(0, true);
    list.pick_favorite_slot(0, "note");
    list.pick_favorite_slot(u32::MAX, "note");
    list.confirm_remove(true);
    list.pick_move_label(1);
    list.long_press(u32::MAX);
    list.open_item(u32::MAX);
    let after = list.snapshot().unwrap();
    assert_eq!(after.actions.sheet, None);
    assert_eq!(after.items, before.items);
    assert!(list.snapshot().unwrap().dialog.is_none());
}

fn toplist(rig: &Rig) -> Arc<GalleryList> {
    let _ = top(rig);
    rig.shell.select(DrawerDestination::Toplist);
    let snapshot = until(&rig.shell, &rig.notices, |shell| {
        matches!(
            shell.stack.last().map(|entry| &entry.destination),
            Some(Destination::Toplist)
        )
    });
    GalleryList::open(&rig.shell, snapshot.stack.last().unwrap().id)
}

#[test]
fn the_toplist_offers_its_sheet_and_the_page_dialog_rejects_bad_input() {
    let rig = rig(page_ok);
    let list = toplist(&rig);
    let snapshot = shown(&rig, &list, |snapshot| snapshot.toplists.is_some());
    let sheet = snapshot.toplists.unwrap();
    assert_eq!(sheet.title, "Toplist");
    let titles: Vec<_> = sheet
        .choices
        .iter()
        .map(|choice| choice.title.as_str())
        .collect();
    assert_eq!(titles, ["All-Time", "Past Year", "Past Month", "Yesterday"]);
    assert!(sheet.choices[0].selected);

    list.pick_toplist("12");
    let picked = shown(&rig, &list, |snapshot| {
        snapshot
            .toplists
            .as_ref()
            .is_some_and(|sheet| sheet.choices[1].selected)
    });
    assert_eq!(picked.title, "Past Year");

    shown(&rig, &list, |snapshot| snapshot.body == ListBody::Rows);
    list.fab(ListFab::GoTo);
    let asked = list.snapshot().unwrap().dialog;
    let Some(ListDialog::Page { title, hint, error }) = asked else {
        panic!("the page dialog is not open");
    };
    assert_eq!((title.as_str(), error), ("Go to", None));
    assert!(hint.starts_with("Page "));
    list.submit_page("abc");
    let Some(ListDialog::Page { error, .. }) = list.snapshot().unwrap().dialog else {
        panic!("the dialog closed");
    };
    assert_eq!(error.as_deref(), Some("Invalid number"));
    list.submit_page("9999");
    let Some(ListDialog::Page { error, .. }) = list.snapshot().unwrap().dialog else {
        panic!("the dialog closed");
    };
    assert_eq!(error.as_deref(), Some("Out of range"));
    list.cancel_dialog();
    assert_eq!(list.snapshot().unwrap().dialog, None);
    list.fab(ListFab::LastPage);
    list.pick_date("2026-01-01");
}

pub(in crate::ffi) struct Listener(pub std::sync::mpsc::Sender<Result<DecodedImage, ImageFailure>>);

impl ImageListener for Listener {
    fn loaded(&self, image: DecodedImage) {
        self.0.send(Ok(image)).unwrap();
    }

    fn failed(&self, failure: ImageFailure) {
        self.0.send(Err(failure)).unwrap();
    }
}

fn key() -> ThumbnailKey {
    ThumbnailKey {
        key: "ab/cd/page.png".to_owned(),
        gid: 7,
    }
}

#[test]
fn a_thumbnail_loads_as_premultiplied_pixels() {
    let rig = rig(page_ok);
    let _ = top(&rig);
    let images = rig.shell.images();
    assert!(images.memory_budget() > 0);
    let (sender, receiver) = channel();
    let _ticket = images.request(key(), Box::new(Listener(sender)));
    let image = receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    assert_eq!((image.width, image.height), (32, 48));
    assert_eq!(image.rgba.len(), 32 * 48 * 4);
    images.trim_memory(80);
}

#[test]
fn a_thumbnail_the_site_does_not_have_fails_and_a_prefetch_warms_the_disk() {
    let rig = rig(|| Reply::status(404, ""));
    let _ = top(&rig);
    let images = rig.shell.images();
    let (sender, receiver) = channel();
    let _ticket = images.request(key(), Box::new(Listener(sender)));
    let failure = receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap_err();
    assert!(matches!(failure, ImageFailure::Failed { .. }));
    images.prefetch(vec![ThumbnailKey {
        key: "other/key.png".to_owned(),
        gid: 8,
    }]);
    rig.server.wait_target("/other/key.png");
}

#[test]
fn a_cancelled_request_is_never_answered() {
    let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let server_gate = Arc::clone(&gate);
    let rig = rig(move || {
        let (lock, condvar) = &*server_gate;
        let mut open = lock.lock().unwrap();
        while !*open {
            open = condvar.wait(open).unwrap();
        }
        page_ok()
    });
    let _ = top(&rig);
    let (sender, receiver) = channel();
    let ticket = rig
        .shell
        .images()
        .request(key(), Box::new(Listener(sender)));
    ticket.cancel();
    ticket.cancel();
    {
        let (lock, condvar) = &*gate;
        *lock.lock().unwrap() = true;
        condvar.notify_all();
    }
    let (probe_tx, probe_rx) = channel();
    let _probe = rig.shell.images().request(
        ThumbnailKey {
            key: "other/key.png".to_owned(),
            gid: 8,
        },
        Box::new(Listener(probe_tx)),
    );
    assert!(probe_rx.recv_timeout(Duration::from_secs(10)).is_ok());
    assert!(receiver.try_recv().is_err());
}

#[test]
fn a_shell_without_services_cannot_load_images() {
    let (shell, _notices) = started(&[], || Err("no services".to_owned()));
    let images = shell.images();
    let (sender, receiver) = channel();
    let ticket = images.request(key(), Box::new(Listener(sender)));
    assert_eq!(
        receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .unwrap_err(),
        ImageFailure::Unavailable
    );
    ticket.cancel();
    images.prefetch(vec![key()]);
    images.trim_memory(80);
    assert_eq!(images.memory_budget(), 0);
}

fn picture(frames: Vec<Vec<u8>>) -> Arc<Image> {
    Image::new(Content {
        width: 1,
        height: 1,
        format: Format::Png,
        residency: Residency::Hardware,
        frames: frames
            .into_iter()
            .map(|rgba| Frame {
                rgba,
                duration: Duration::ZERO,
            })
            .collect(),
        plays: None,
    })
}

#[test]
fn an_image_without_frames_has_no_pixels() {
    assert!(super::super::images::pixels(&picture(Vec::new()), 0).is_none());
}

#[test]
fn the_pixels_of_an_image_nobody_else_holds_are_taken_whole() {
    let still = picture(vec![vec![1, 2, 3, 128]]);
    let taken = super::super::images::owned_pixels(still, 0).unwrap();
    assert_eq!((taken.width, taken.height), (1, 1));
    assert_eq!(taken.rgba, [1, 2, 3, 128]);
}

#[test]
fn the_pixels_of_an_image_another_holder_keeps_are_copied() {
    let animation = picture(vec![vec![1, 2, 3, 128], vec![4, 5, 6, 255]]);
    let held = Arc::clone(&animation);
    let taken = super::super::images::owned_pixels(animation, 1).unwrap();
    assert_eq!(taken.rgba, [4, 5, 6, 255]);
    assert_eq!(
        super::super::images::pixels(&held, 0).unwrap().rgba,
        [1, 2, 3, 128]
    );
}

#[test]
fn a_frame_an_image_does_not_have_is_taken_as_no_pixels() {
    let still = picture(vec![vec![1, 2, 3, 128]]);
    let held = Arc::clone(&still);
    assert!(super::super::images::owned_pixels(still, 1).is_none());
    assert!(super::super::images::owned_pixels(picture(Vec::new()), 0).is_none());
    assert!(super::super::images::owned_pixels(held, 1).is_none());
}

#[test]
fn each_frame_of_an_animation_has_its_own_pixels() {
    let animation = picture(vec![vec![1, 2, 3, 128], vec![4, 5, 6, 255]]);
    let first = super::super::images::pixels(&animation, 0).unwrap();
    assert_eq!(first.rgba, [1, 2, 3, 128]);
    let second = super::super::images::pixels(&animation, 1).unwrap();
    assert_eq!(second.rgba, [4, 5, 6, 255]);
    assert!(super::super::images::pixels(&animation, 2).is_none());
}
