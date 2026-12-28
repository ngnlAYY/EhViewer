use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use ehviewer_domain::destination::DrawerItem;
use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Value;
use ehviewer_screen_rules::shell::intent::{Intent, Shared, Uri};
use ehviewer_screens::settings::SettingsModel;
use ehviewer_screens::sign_in::SignInModel;
use tempfile::TempDir;

use super::launch::{self, Started};
use super::reader::PageSize;
use super::{
    BarSnapshot, Destination, DrawerDestination, EntryAccount, EntryActions, EntrySearch,
    GalleryAction, ListQuery, PageRenderer, Phase, PlatformFacts, SavedEntry, SavedStack, Shell,
    ShellListener, ShellSnapshot,
};
use crate::screens::Facts;
use crate::services::Services;
use crate::services::testing::{closed_origin, start_at};

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Notice {
    Changed,
    Entry(u64),
}

/// Tells a test each notice; a shell that outlives its test tells nobody.
pub(super) struct Notices {
    sender: Sender<Notice>,
    /// The directory of the shell's services, removed with the shell.
    _root: Option<TempDir>,
}

impl ShellListener for Notices {
    fn changed(&self) {
        let _ = self.sender.send(Notice::Changed);
    }

    fn entry_changed(&self, entry: u64) {
        let _ = self.sender.send(Notice::Entry(entry));
    }
}

/// How long an expected notice may take: far longer than any test needs.
pub(super) const PATIENCE: Duration = Duration::from_secs(300);

struct NoPages;

impl PageRenderer for NoPages {
    fn upload(&self, _: u64, _: u32, _: u32, _: PageSize, _: u64, _: bool) -> bool {
        false
    }

    fn discard(&self, _: u64) {}
}

/// A benchmark build: the startup checks, which reach the release server,
/// do not run in tests.
pub(super) const FACTS: Facts = Facts {
    has_network: true,
    sdk: 34,
    benchmark: true,
};

pub(super) fn tags(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|tag| (*tag).to_owned()).collect()
}

pub(super) fn started(
    locales: &[&str],
    launch: impl FnOnce() -> Result<Started, String> + Send + 'static,
) -> (Arc<Shell>, Receiver<Notice>) {
    listened(locales, None, launch)
}

/// A shell over services in a temporary directory, which `launch` is given.
pub(super) fn rooted(
    locales: &[&str],
    launch: impl FnOnce(&Path) -> Result<Started, String> + Send + 'static,
) -> (Arc<Shell>, Receiver<Notice>) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().to_owned();
    listened(locales, Some(root), move || launch(&path))
}

fn listened(
    locales: &[&str],
    root: Option<TempDir>,
    launch: impl FnOnce() -> Result<Started, String> + Send + 'static,
) -> (Arc<Shell>, Receiver<Notice>) {
    let (sender, receiver) = channel();
    let notices = Notices {
        sender,
        _root: root,
    };
    let shell = Shell::with_launcher(tags(locales), Box::new(notices), launch);
    (shell, receiver)
}

/// A shell over services in a temporary directory; `setup` stores settings
/// before the navigator reads them.
pub(super) fn running(
    locales: &[&str],
    restored: Option<ehviewer_screens::navigator::SavedStack>,
    setup: impl FnOnce(&Services) + Send + 'static,
) -> (Arc<Shell>, Receiver<Notice>) {
    rooted(locales, move |root| {
        let services = start_at(root, &closed_origin()).unwrap();
        setup(&services);
        launch::begin(&Arc::new(services), FACTS, restored)
    })
}

pub(super) fn signed_in(services: &Services) {
    services
        .settings
        .change(|preferences| {
            preferences.set(catalog::NEED_SIGN_IN.key.to_owned(), Value::Boolean(false));
        })
        .unwrap();
}

pub(super) fn until(
    shell: &Shell,
    notices: &Receiver<Notice>,
    done: impl Fn(&ShellSnapshot) -> bool,
) -> ShellSnapshot {
    loop {
        let snapshot = shell.snapshot();
        if done(&snapshot) {
            return snapshot;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
}

/// Waits until the search bar that `bar` reads suggests exactly `keywords`,
/// given in sorted order: two searches recorded in one millisecond show in
/// either order.
pub(super) fn until_suggested(
    notices: &Receiver<Notice>,
    bar: impl Fn() -> Option<BarSnapshot>,
    keywords: &[&str],
) {
    loop {
        if let Some(bar) = bar() {
            let mut shown: Vec<_> = bar.suggestions.iter().map(|row| &*row.keyword).collect();
            shown.sort_unstable();
            if shown == keywords {
                return;
            }
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
}

/// Delivers `intent` as the launch of an activity does.
pub(super) fn deliver(shell: &Shell, intent: Intent) {
    shell.inner.act(|navigator| navigator.deliver(intent));
}

fn view(text: &str) -> Intent {
    Intent::View(Uri::Other {
        text: text.to_owned(),
    })
}

pub(super) fn ready(snapshot: &ShellSnapshot) -> bool {
    snapshot.phase == Phase::Ready && !snapshot.stack.is_empty()
}

pub(super) fn destinations(snapshot: &ShellSnapshot) -> Vec<Destination> {
    snapshot
        .stack
        .iter()
        .map(|entry| entry.destination.clone())
        .collect()
}

#[test]
fn the_drawer_lists_the_destinations_in_the_base_locale() {
    let (shell, notices) = running(&[], None, signed_in);
    let snapshot = until(&shell, &notices, ready);
    let labels: Vec<_> = snapshot
        .application
        .drawer
        .entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Homepage",
            "Subscription",
            "What's hot",
            "Toplist",
            "Favourite",
            "History",
            "Downloads",
            "Settings"
        ]
    );
    let selected: Vec<_> = snapshot
        .application
        .drawer
        .entries
        .iter()
        .filter(|entry| entry.selected)
        .map(|entry| entry.destination)
        .collect();
    assert_eq!(selected, [DrawerDestination::HomePage]);
    assert!(snapshot.application.drawer.gestures);
}

#[test]
fn the_labels_follow_the_device_locale() {
    let (shell, notices) = running(&["zh-Hans-CN"], None, signed_in);
    let snapshot = until(&shell, &notices, ready);
    assert_eq!(snapshot.application.drawer.entries[0].label, "主页");
    shell.set_locales(tags(&["de-DE"]));
    until(&shell, &notices, |snapshot| {
        snapshot.application.drawer.entries[0].label == "Startseite"
    });
}

#[test]
fn the_translations_follow_the_language_shown() {
    let (shell, notices) = running(&["zh-Hans-CN"], None, signed_in);
    until(&shell, &notices, ready);
    let services = shell.services().unwrap();
    let mut translations = services.tags.loads();
    for (language, changes) in [("de-DE", true), ("en-US", false), ("zh-TW", true)] {
        shell.set_locales(tags(&[language]));
        assert_eq!(translations.has_changed().unwrap(), changes, "{language}");
        translations.borrow_and_update();
    }
}

#[test]
fn the_phase_follows_the_start() {
    let (release, wait_for_release) = channel::<()>();
    let (shell, notices) = started(&[], move || {
        wait_for_release.recv().unwrap();
        Err("no platform".to_owned())
    });
    let snapshot = shell.snapshot();
    assert_eq!(snapshot.phase, Phase::Starting);
    assert_eq!(snapshot.stack, [] as [_; 0]);
    assert_eq!(snapshot.application.drawer.entries.len(), 8);
    assert!(!snapshot.application.back_enabled);
    release.send(()).unwrap();
    let snapshot = until(&shell, &notices, |snapshot| {
        snapshot.phase != Phase::Starting
    });
    assert_eq!(
        snapshot.phase,
        Phase::Failed {
            message: "no platform".to_owned()
        }
    );
}

#[test]
fn inputs_before_the_start_do_nothing() {
    let (shell, notices) = started(&[], || Err("later".to_owned()));
    until(&shell, &notices, |snapshot| {
        snapshot.phase != Phase::Starting
    });
    shell.select(DrawerDestination::Downloads);
    shell.drawer_settled(true);
    deliver(&shell, Intent::Main);
    shell.receive_intents();
    shell.confirm_url_text("x".to_owned());
    shell.dismiss_dialog();
    assert!(!shell.back());
    assert_eq!(shell.save_stack(), None);
    assert_eq!(shell.snapshot().stack, [] as [_; 0]);
}

#[test]
fn a_host_without_a_platform_fails_to_start() {
    let (sender, notices) = channel();
    let shell = Shell::start(
        Vec::new(),
        PlatformFacts {
            has_network: true,
            sdk: 34,
            benchmark: false,
        },
        None,
        Box::new(Notices {
            sender,
            _root: None,
        }),
        Box::new(NoPages),
    );
    notices.recv_timeout(PATIENCE).unwrap();
    assert!(matches!(shell.snapshot().phase, Phase::Failed { .. }));
}

#[test]
fn a_setting_that_cannot_be_read_fails_the_start() {
    let (shell, notices) = running(&[], None, |services| {
        services
            .settings
            .change(|preferences| {
                preferences.set(catalog::LAUNCH_PAGE.key.to_owned(), Value::Boolean(true));
            })
            .unwrap();
    });
    let snapshot = until(&shell, &notices, |snapshot| {
        snapshot.phase != Phase::Starting
    });
    assert!(matches!(snapshot.phase, Phase::Failed { .. }));
}

#[test]
fn the_drawer_opens_the_destination_and_back_unwinds() {
    let (shell, notices) = running(&[], None, signed_in);
    let first = until(&shell, &notices, ready);
    assert_eq!(first.stack.len(), 1);
    assert!(first.stack[0].root);
    assert!(!first.application.back_enabled);

    shell.drawer_settled(true);
    assert!(shell.snapshot().application.drawer.open);
    shell.select(DrawerDestination::Settings);
    let snapshot = shell.snapshot();
    assert!(!snapshot.application.drawer.open);
    assert_eq!(
        destinations(&snapshot),
        [Destination::HomePage, Destination::Settings]
    );
    assert!(!snapshot.stack[1].root);
    assert!(snapshot.stack[1].id > snapshot.stack[0].id);
    assert!(snapshot.application.back_enabled);

    shell.drawer_settled(true);
    assert!(shell.back());
    assert!(!shell.snapshot().application.drawer.open);
    assert!(shell.back());
    assert_eq!(destinations(&shell.snapshot()), [Destination::HomePage]);
    assert!(!shell.back());
}

#[test]
fn urls_and_intents_open_their_destinations() {
    let (shell, notices) = running(&[], None, signed_in);
    until(&shell, &notices, ready);
    deliver(&shell, view("https://e-hentai.org/g/1/0123456789/"));
    deliver(
        &shell,
        Intent::StartDownloadScene {
            clear_download_service: false,
        },
    );
    deliver(
        &shell,
        Intent::View(Uri::File {
            path: "/data/a.zip".to_owned(),
        }),
    );
    let snapshot = shell.snapshot();
    assert_eq!(
        destinations(&snapshot)[1..],
        [
            Destination::GalleryDetail {
                gid: 1,
                token: "0123456789".to_owned(),
                page: 0
            },
            Destination::Downloads,
            Destination::ReaderArchive {
                source: "/data/a.zip".to_owned()
            }
        ]
    );
    shell.receive_intents();
}

#[test]
fn a_link_nobody_reads_is_offered_for_editing() {
    let (shell, notices) = running(&[], None, signed_in);
    until(&shell, &notices, ready);
    deliver(&shell, Intent::Send(Shared::Text("cat".to_owned())));
    assert!(matches!(
        destinations(&shell.snapshot())[1],
        Destination::GalleryList { .. }
    ));
    deliver(&shell, view("nonsense"));
    let prompt = shell.snapshot().application.url_prompt.unwrap();
    assert_eq!(
        (prompt.title.as_str(), prompt.text.as_str()),
        ("Can't parse the URL", "nonsense")
    );
    shell.confirm_url_text("edited".to_owned());
    assert_eq!(shell.snapshot().application.url_prompt, None);
    deliver(&shell, view("again"));
    shell.dismiss_dialog();
    assert_eq!(shell.snapshot().application.url_prompt, None);
}

#[test]
fn a_sign_in_replaces_the_gated_stack_and_reports_the_shell() {
    let (shell, notices) = running(&[], None, |_| ());
    let gated = until(&shell, &notices, ready);
    assert_eq!(destinations(&gated), [Destination::SignIn]);
    assert!(!gated.application.drawer.gestures);
    let sign_in = gated.stack[0].id;

    shell
        .access(sign_in)
        .write::<SignInModel, _>(SignInModel::enter_guest)
        .unwrap();
    // The snapshot can be new before the notice of it is sent.
    let mut reported = false;
    let after = loop {
        let snapshot = shell.snapshot();
        if reported && destinations(&snapshot) != [Destination::SignIn] {
            break snapshot;
        }
        reported |= notices.recv_timeout(PATIENCE).unwrap() == Notice::Changed;
    };
    assert_eq!(destinations(&after), [Destination::HomePage]);
    assert_ne!(after.stack[0].id, sign_in);
}

#[test]
fn a_change_inside_one_entry_does_not_report_the_shell() {
    let (shell, notices) = running(&[], None, |_| ());
    let gated = until(&shell, &notices, ready);
    let sign_in = gated.stack[0].id;
    let _ = notices.try_iter().count();

    shell
        .access(sign_in)
        .write::<SignInModel, _>(SignInModel::toggle_password_visibility)
        .unwrap();
    // The same effective locale leaves the snapshot equal too.
    shell.set_locales(tags(&["en-US"]));
    let told: Vec<_> = notices.try_iter().collect();
    assert!(told.contains(&Notice::Entry(sign_in)));
    assert!(!told.contains(&Notice::Changed));

    shell.tip("snack".to_owned());
    assert!(notices.try_iter().any(|notice| notice == Notice::Changed));
}

#[test]
fn an_entry_without_a_shared_part_ignores_its_inputs() {
    let (shell, notices) = running(&[], None, |_| ());
    let gated = until(&shell, &notices, ready);
    let entry = gated.stack[0].id;

    let actions = EntryActions::open(&shell, entry);
    actions.pick(GalleryAction::Read);
    actions.pick_download_label(0, false);
    actions.pick_favorite_slot(0, "");
    actions.confirm_remove(false);
    actions.pick_move_label(0);
    actions.answer_replacement(true);
    actions.dismiss();
    actions.dismiss_notice();
    let search = EntrySearch::open(&shell, entry);
    search.set_expanded(true);
    search.set_text("a");
    search.submit("a");
    search.tap_suggestion(0);
    search.delete_suggestion(0);
    search.answer_delete(true);
    search.open_image_search();
    let account = EntryAccount::open(&shell, entry);
    account.tapped();
    account.sign_in_confirmed();
    account.reset_limits();
    account.dismiss_dialog();
    account.dismiss_notice();

    assert_eq!(destinations(&shell.snapshot()), [Destination::SignIn]);
}

#[test]
fn an_access_reaches_the_model_of_its_entry_by_type() {
    let (shell, notices) = running(&[], None, signed_in);
    let snapshot = until(&shell, &notices, ready);
    let access = shell.access(snapshot.stack[0].id);
    assert_eq!(access.read::<SignInModel, _>(|_| 1), None);
    assert_eq!(access.write::<SettingsModel, _>(|_| 1), None);
    assert!(shell.access(99).read::<SettingsModel, _>(|_| 1).is_none());
    let (idle, _) = started(&[], || Err("none".to_owned()));
    assert!(idle.access(0).read::<SettingsModel, _>(|_| 1).is_none());
}

/// The saved stack of `shell` once the detail on top failed to load from the
/// closed origin, so the two saves a test compares do not race the load.
fn saved_once_failed(shell: &Shell, notices: &Receiver<Notice>) -> SavedStack {
    loop {
        let saved = shell.save_stack().unwrap();
        if saved
            .entries
            .last()
            .and_then(|entry| entry.state.as_deref())
            .is_some_and(|state| state.contains("\"message\""))
        {
            return saved;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
}

#[test]
fn the_saved_stack_restores_the_destinations() {
    let (shell, notices) = running(&[], None, signed_in);
    until(&shell, &notices, ready);
    shell.select(DrawerDestination::Favourites);
    deliver(&shell, view("https://e-hentai.org/g/7/0123456789/"));
    let saved = saved_once_failed(&shell, &notices);
    assert_eq!(saved.entries.len(), 3);
    assert!(saved.entries.iter().all(|entry| entry.state.is_some()));
    assert!(saved.entries.iter().all(|entry| entry.id.is_some()));

    let restored = super::shell::restored(saved.clone());
    assert!(restored.entries.iter().all(|entry| entry.saved.is_some()));
    let (again, notices) = running(&[], Some(restored), signed_in);
    let snapshot = until(&again, &notices, ready);
    assert_eq!(destinations(&snapshot), destinations(&shell.snapshot()));
    assert_eq!(saved_once_failed(&again, &notices), saved);
    let selected = snapshot
        .application
        .drawer
        .entries
        .iter()
        .filter(|e| e.selected)
        .count();
    assert_eq!(selected, 0);
}

#[test]
fn the_start_takes_the_stack_the_platform_saved() {
    let saved = SavedStack {
        version: 1,
        entries: vec![
            SavedEntry {
                id: None,
                destination: Destination::History,
                state: None,
            },
            SavedEntry {
                id: None,
                destination: Destination::GalleryList {
                    query: ListQuery {
                        mode: 0,
                        previous: None,
                        next: Some("n".to_owned()),
                        seek: None,
                        range: 0,
                        category: -1,
                        keyword: Some("cat".to_owned()),
                        image_hash: None,
                        language: -1,
                        advanced_search: -1,
                        minimum_rating: -1,
                        page_from: -1,
                        page_to: -1,
                    },
                },
                state: None,
            },
        ],
    };
    let (sender, notices) = channel();
    let facts = PlatformFacts {
        has_network: true,
        sdk: 34,
        benchmark: false,
    };
    // Off Android the services do not start; the restored value reaches the
    // launcher all the same.
    let shell = Shell::start(
        Vec::new(),
        facts,
        Some(saved),
        Box::new(Notices {
            sender,
            _root: None,
        }),
        Box::new(NoPages),
    );
    notices.recv_timeout(PATIENCE).unwrap();
    assert!(matches!(shell.snapshot().phase, Phase::Failed { .. }));
}

#[test]
fn every_drawer_item_has_its_destination() {
    for item in DrawerItem::ALL {
        let destination = DrawerDestination::from(item);
        assert_eq!(DrawerItem::from(destination), item);
    }
}

#[test]
fn every_destination_round_trips_through_the_boundary() {
    use ehviewer_screens::navigator::{Query, Target};
    let query = Query {
        mode: 2,
        previous: Some("p".to_owned()),
        next: None,
        seek: Some("s".to_owned()),
        range: 3,
        category: 5,
        keyword: Some("k".to_owned()),
        image_hash: Some("h".to_owned()),
        language: 1,
        advanced_search: 2,
        minimum_rating: 3,
        page_from: 4,
        page_to: 5,
    };
    let targets = [
        Target::SignIn,
        Target::WebViewSignIn,
        Target::HomePage,
        Target::Subscription,
        Target::Whatshot,
        Target::Toplist,
        Target::Favourites,
        Target::History,
        Target::Downloads,
        Target::Settings,
        Target::DownloadSettings,
        Target::EhSettings,
        Target::PrivacySettings,
        Target::AdvancedSettings,
        Target::AboutSettings,
        Target::Filter,
        Target::MyTags,
        Target::UserConfig,
        Target::Licenses,
        Target::GalleryList(query),
        Target::GalleryDetail {
            gid: 1,
            token: "t".to_owned(),
            page: 2,
        },
        Target::GalleryComments { gid: 3 },
        Target::Progress {
            gid: 4,
            page_token: "p".to_owned(),
            page_index: 5,
        },
        Target::Reader {
            gid: 6,
            token: "r".to_owned(),
            page: -1,
        },
        Target::ReaderArchive {
            source: "/a.zip".to_owned(),
        },
        Target::ImageSearch,
    ];
    for target in targets {
        assert_eq!(Target::from(Destination::from(&target)), target);
    }
}

#[test]
fn shell_access_and_startup_conversions_cover_root_dialogs_snackbars_and_toasts() {
    use ehviewer_i18n::{Catalog, Locale};
    use ehviewer_screen_rules::shell::snackbar::{Duration as SnackDuration, Message, Snackbar};
    use ehviewer_screens::env::{Failure, Offer};
    use ehviewer_screens::root::{Dialog, Shown, Toast};

    use super::{RootDialog, startup};

    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    for message in [
        Message::NoNetwork,
        Message::UpdateFailed("boom".to_owned()),
        Message::Tip("tip".to_owned()),
        Message::MeteredNetwork,
        Message::ClipboardGalleryUrl,
    ] {
        let shown = Shown {
            serial: 1,
            snackbar: Snackbar {
                message,
                action: true,
                dismiss_action: true,
                duration: SnackDuration::Indefinite,
            },
            failure: Some(Failure::new("detail")),
        };
        let snap = startup::snackbar(catalog, &shown);
        assert_eq!(snap.serial, 1);
    }
    let no_failure = Shown {
        serial: 2,
        snackbar: Snackbar {
            message: Message::UpdateFailed("boom".to_owned()),
            action: false,
            dismiss_action: true,
            duration: SnackDuration::Short,
        },
        failure: None,
    };
    assert_eq!(startup::snackbar(catalog, &no_failure).serial, 2);
    let toast = startup::toast(&Toast {
        id: 7,
        text: "hello".to_owned(),
    });
    assert_eq!((toast.id, toast.text.as_str()), (7, "hello"));

    assert!(matches!(
        startup::dialog(catalog, &Dialog::DownloadLocation),
        RootDialog::DownloadLocation { .. }
    ));
    assert!(matches!(
        startup::dialog(catalog, &Dialog::AppLinks { checked: true }),
        RootDialog::AppLinks { checked: true, .. }
    ));
    assert!(matches!(
        startup::dialog(
            catalog,
            &Dialog::NewVersion(Offer {
                version: "2.0".to_owned(),
                changelog: "fixes".to_owned(),
                link: "https://example.org/app.apk".to_owned(),
            }),
        ),
        RootDialog::NewVersion { .. }
    ));

    let (shell, notices) = running(&["en-US"], None, signed_in);
    let snap = until(&shell, &notices, ready);
    let entry = snap.stack[0].id;
    let access = shell.access(entry);
    assert!(
        access
            .snapshot_with(
                |_: &ehviewer_screens::gallery_list::GalleryListModel, _, clock| clock.is_some()
            )
            .unwrap_or(false)
    );

    shell.tip("snack".to_owned());
    let s = shell.snapshot().application.snackbar.unwrap();
    shell.snackbar_measured(32.0);
    shell.snackbar_finished(s.serial, false);

    shell
        .inner
        .act(|navigator| navigator.tip("toast".to_owned(), true));
    let t = shell.snapshot().application.toast.unwrap();
    shell.toast_shown(t.id);

    shell.side_sheet_settled(true);
    shell.side_sheet_settled(false);
    shell.check_app_link_box(true);
    shell.confirm_dialog();
    shell.cancel_dialog();
    shell.attached();
    shell.resumed();
    shell.paused();
    shell.lock_focused();
    shell.set_locales(vec!["ja".to_owned()]);
    assert_ne!(
        shell.snapshot().application.drawer.entries[0].label,
        "Homepage"
    );
}
