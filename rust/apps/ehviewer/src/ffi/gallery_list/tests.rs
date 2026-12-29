use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use super::super::images::{
    ImageFailure, ImageListener, PixelBuffer, ThumbnailKey, lend, lend_frame,
};
use super::super::tests::{FACTS, Notice, PATIENCE, signed_in, started, until};
use super::super::{Destination, DrawerDestination, EntryActions, Phase, Shell, ShellSnapshot};
use super::{GalleryAction, GalleryList, GalleryListSnapshot, ListBody, ListDialog, ListFab};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, TestHost, routes};
use crate::services::{Desktop, Services};
use ehviewer_effects::recorder::Recorder;
use ehviewer_http::Route;
use ehviewer_locks::Locked;
use ehviewer_reader::picture::{Content, Format, Forward, Frame, Image, Playback, Residency, Size};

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
    rig_hosted(restored, site, |desktop| Services::start(&desktop).unwrap())
}

/// A shell as [`rig_site`] whose effects are recorded.
pub(in crate::ffi) fn rig_recording(
    restored: Option<ehviewer_screens::navigator::SavedStack>,
    site: impl Fn(&str) -> Reply + Send + Sync + 'static,
) -> (Rig, Arc<Recorder>) {
    let recorder = std::sync::OnceLock::new();
    let rig = rig_hosted(restored, site, |desktop| {
        let mut host = TestHost::new(desktop);
        host.record_effects = true;
        let services = Services::start(&host).unwrap();
        let _ = recorder.set(host.recorder.locked().clone().expect("recorded effects"));
        services
    });
    (rig, recorder.into_inner().expect("started"))
}

fn rig_hosted(
    restored: Option<ehviewer_screens::navigator::SavedStack>,
    site: impl Fn(&str) -> Reply + Send + Sync + 'static,
    start: impl FnOnce(Desktop) -> Services,
) -> Rig {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(move |request| site(&request.target)));
    let root = tempfile::tempdir().unwrap();
    let mut routed = routes(&server.origin());
    routed.push(Route {
        host: "ehgt.org".to_owned(),
        origin: server.origin(),
    });
    let services = start(Desktop::new(root.path()).with_routes(routed));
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
        if let Some(snapshot) = list.snapshot(0)
            && done(&snapshot)
        {
            return snapshot;
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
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

fn subscription_failure(html: &'static str) -> String {
    let rig = rig_site(None, move |target| {
        if target.starts_with("/watched") {
            Reply::ok(html)
        } else {
            Reply::ok(LIST.replace("ir irr", "ir"))
        }
    });
    let _ = loaded(&rig);
    rig.shell.select(DrawerDestination::Subscription);
    let subscription = until(&rig.shell, &rig.notices, |snapshot| {
        snapshot.stack.len() == 2
    });
    let list = GalleryList::open(&rig.shell, subscription.stack[1].id);
    let snapshot = shown(&rig, &list, |snapshot| {
        matches!(snapshot.body, ListBody::Failed { .. })
    });
    let ListBody::Failed { message, .. } = snapshot.body else {
        unreachable!("the body failed");
    };
    message
}

#[test]
fn an_empty_watched_list_says_to_subscribe_only_when_no_tag_is_watched() {
    assert_eq!(
        subscription_failure("<!doctype html><html><body></body></html>"),
        "The World is Big and the panda sit alone"
    );
    assert_eq!(
        subscription_failure(
            "<!doctype html><html><body><p class='searchwarn'>You do not have any watched \
             tags</p></body></html>"
        ),
        "Subscribe to tags in Settings->EH->My tags"
    );
}

#[test]
fn a_handle_of_another_entry_has_no_snapshot() {
    let rig = rig(page_ok);
    let (_, entry) = top(&rig);
    assert!(
        GalleryList::open(&rig.shell, entry + 100)
            .snapshot(0)
            .is_none()
    );
    assert_eq!(
        GalleryList::open(&rig.shell, entry + 100).prefetch(0),
        [] as [_; 0]
    );
}

#[test]
fn the_stored_grid_choice_is_shown() {
    let rig = rig(page_ok);
    let (list, snapshot) = loaded(&rig);
    assert!(!snapshot.layout.grid);
    rig.services
        .settings
        .change(|preferences| {
            preferences.set(
                "list_mode_2".to_owned(),
                ehviewer_preferences::preferences::Value::Integer(1),
            );
        })
        .unwrap();
    assert!(list.snapshot(0).unwrap().layout.grid);
}

#[test]
fn a_caller_that_holds_the_rows_is_sent_none_until_the_locale_changes() {
    let rig = rig(page_ok);
    let (list, first) = loaded(&rig);
    assert_eq!(first.patch.at, None);
    assert_eq!(
        usize::try_from(first.patch.total).unwrap(),
        first.items.len()
    );

    let again = list.snapshot(first.patch.revision).unwrap();
    assert_eq!(again.patch.at, Some(Vec::new()));
    assert_eq!(again.items, [] as [_; 0]);

    rig.shell.set_locales(vec!["de-DE".to_owned()]);
    let localized = list.snapshot(first.patch.revision).unwrap();
    assert_eq!(localized.patch.at, None);
    assert_eq!(localized.items.len(), first.items.len());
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
    let menu = list.snapshot(0).unwrap().actions.sheet;
    let Some(super::ActionSheet::Menu { title, rows }) = menu else {
        panic!("the menu is not open");
    };
    assert_eq!(title, snapshot.items[0].title);
    let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["Read", "Download", "Remove from favourites"]);
    assert_eq!(rows[0].action, GalleryAction::Read);
    let actions = actions(&rig);
    // No question about an earlier download shows, so its answer does nothing.
    let shown = list.snapshot(0).unwrap().actions.sheet;
    actions.answer_replacement(true);
    assert_eq!(list.snapshot(0).unwrap().actions.sheet, shown);
    actions.dismiss();
    assert_eq!(list.snapshot(0).unwrap().actions.sheet, None);
    actions.dismiss_notice();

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
    let actions = actions(&rig);
    list.long_press(0);
    actions.pick(GalleryAction::Unfavorite);
    let shown = shown(&rig, &list, |snapshot| snapshot.actions.notice.is_some());
    assert_ne!(shown.actions.notice.unwrap(), "");
    actions.dismiss_notice();
    assert_eq!(list.snapshot(0).unwrap().actions.notice, None);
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
    let snapshot = list.snapshot(0).unwrap();
    assert!(snapshot.fabs_hidden && snapshot.fabs_expanded);
    while rig.server.targets().len() == before {
        rig.notices.recv_timeout(PATIENCE).unwrap();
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
    assert!(!list.snapshot(0).unwrap().fabs_expanded);
    assert!(!rig.shell.back());
}

#[test]
fn answers_to_a_sheet_that_is_not_open_change_nothing() {
    let rig = rig(page_ok);
    let (list, before) = loaded(&rig);
    let actions = actions(&rig);
    for action in [
        GalleryAction::Read,
        GalleryAction::Download,
        GalleryAction::DeleteDownload,
        GalleryAction::Favorite,
        GalleryAction::Unfavorite,
        GalleryAction::Move,
    ] {
        actions.pick(action);
    }
    actions.pick_download_label(0, true);
    actions.pick_favorite_slot(0, "note");
    actions.pick_favorite_slot(u32::MAX, "note");
    actions.confirm_remove(true);
    actions.pick_move_label(1);
    list.long_press(u32::MAX);
    list.open_item(u32::MAX);
    let after = list.snapshot(0).unwrap();
    assert_eq!(after.actions.sheet, None);
    assert_eq!(after.items, before.items);
    assert!(list.snapshot(0).unwrap().dialog.is_none());
}

fn actions(rig: &Rig) -> Arc<EntryActions> {
    EntryActions::open(&rig.shell, top(rig).1)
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
    let asked = list.snapshot(0).unwrap().dialog;
    let Some(ListDialog::Page { title, hint, error }) = asked else {
        panic!("the page dialog is not open");
    };
    assert_eq!((title.as_str(), error), ("Go to", None));
    assert!(hint.starts_with("Page "));
    list.submit_page("abc");
    let Some(ListDialog::Page { error, .. }) = list.snapshot(0).unwrap().dialog else {
        panic!("the dialog closed");
    };
    assert_eq!(error.as_deref(), Some("Invalid number"));
    list.submit_page("9999");
    let Some(ListDialog::Page { error, .. }) = list.snapshot(0).unwrap().dialog else {
        panic!("the dialog closed");
    };
    assert_eq!(error.as_deref(), Some("Out of range"));
    list.cancel_dialog();
    assert_eq!(list.snapshot(0).unwrap().dialog, None);
    list.fab(ListFab::LastPage);
    list.pick_date("2026-01-01");
}

pub(in crate::ffi) struct Listener(pub std::sync::mpsc::Sender<Result<PixelBuffer, ImageFailure>>);

impl ImageListener for Listener {
    fn loaded(&self, image: PixelBuffer) {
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
    let image = receiver.recv_timeout(PATIENCE).unwrap().unwrap();
    assert_eq!((image.width, image.height), (32, 48));
    assert_ne!(image.address, 0);
}

#[test]
fn a_thumbnail_the_site_does_not_have_fails_and_a_prefetch_warms_the_disk() {
    let rig = rig(|| Reply::status(404, ""));
    let _ = top(&rig);
    let images = rig.shell.images();
    let (sender, receiver) = channel();
    let _ticket = images.request(key(), Box::new(Listener(sender)));
    let failure = receiver.recv_timeout(PATIENCE).unwrap().unwrap_err();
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
    assert!(probe_rx.recv_timeout(PATIENCE).is_ok());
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
    assert_eq!(images.memory_budget(), 0);
}

fn picture(frames: Vec<Vec<u8>>) -> Arc<Image> {
    Image::new(Content {
        width: 1,
        height: 1,
        layout: Size {
            width: 1,
            height: 1,
        },
        source: Size {
            width: 1,
            height: 1,
        },
        format: Format::Png,
        residency: Residency::Hardware,
        frames: frames
            .into_iter()
            .map(|rgba| Frame {
                rgba,
                duration: Duration::ZERO,
            })
            .collect(),
        playback: None,
        plays: None,
    })
}

#[test]
fn an_image_lends_the_pixels_of_the_frame_it_has() {
    let animation = picture(vec![vec![1, 2, 3, 128], vec![4, 5, 6, 255]]);
    let frames = animation.content().unwrap();
    for (index, frame) in frames.frames.iter().enumerate() {
        let mut lent = None;
        assert!(lend(&animation, index, |pixels| lent = Some(pixels)));
        assert_eq!(
            lent,
            Some(PixelBuffer {
                width: 1,
                height: 1,
                address: frame.rgba.as_ptr().addr() as u64,
            })
        );
    }
    assert!(!lend(&animation, 2, |_| panic!("no such frame")));
}

/// Draws one-pixel frames whose first byte counts them; the third fails.
#[derive(Debug)]
struct Counting([u8; 4]);

impl Forward for Counting {
    fn rewind(&mut self) {
        self.0 = [0; 4];
    }

    fn advance(&mut self) -> Result<(), ehviewer_reader::decode::Error> {
        if self.0[0] == 2 {
            return Err(ehviewer_reader::decode::Error::OutOfMemory);
        }
        self.0[0] += 1;
        Ok(())
    }

    fn canvas(&self) -> &[u8] {
        &self.0
    }
}

#[test]
fn an_animation_lends_the_frames_its_playback_draws() {
    let playback = Playback::new(vec![Duration::ZERO; 3], 4, Box::new(Counting([1, 0, 0, 0])));
    let image = Image::new(Content {
        width: 1,
        height: 1,
        layout: Size {
            width: 1,
            height: 1,
        },
        source: Size {
            width: 1,
            height: 1,
        },
        format: Format::Gif,
        residency: Residency::Software,
        frames: vec![Frame {
            rgba: vec![1, 0, 0, 0],
            duration: Duration::ZERO,
        }],
        playback: Some(Arc::new(playback)),
        plays: None,
    });
    let mut lent = None;
    assert!(lend_frame(&image, 1, |pixels| lent = Some(pixels)));
    assert!(lent.is_some_and(|pixels| (pixels.width, pixels.height) == (1, 1)));
    assert!(!lend_frame(&image, 2, |_| panic!("a failed frame")));
    assert!(!lend_frame(&image, 3, |_| panic!("no such frame")));
    assert!(lend_frame(&image, 0, |_| {}));
    // Without a playback the kept frames are lent.
    let kept = picture(vec![vec![1, 2, 3, 128], vec![4, 5, 6, 255]]);
    assert!(lend_frame(&kept, 1, |_| {}));
    assert!(!lend_frame(&kept, 2, |_| panic!("no such frame")));
}

#[test]
fn an_image_without_pixels_of_its_size_lends_nothing() {
    for frames in [Vec::new(), vec![vec![1, 2, 3]]] {
        assert!(!lend(&picture(frames), 0, |_| panic!("no pixels")));
    }
}
