use std::sync::Arc;
use std::sync::mpsc::Receiver;

use ehviewer_http::Route;
use ehviewer_screens::env::Env;

use super::super::images::{ImageFailure, ImageListener, PixelBuffer};
use super::super::tests::{FACTS, Notice, PATIENCE, signed_in, started, until};
use super::super::{Destination, EntryAccount, EntrySearch, Phase, Shell};
use super::{
    AccountDialog, AdvancedOption, ImageSearchScreen, LimitsBody, LimitsSummary, ListSearch,
    ListSearchSnapshot, SearchDialog, SuggestionSource,
};
use crate::ffi::launch;
use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};

const LIST: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_list.html");
const HOME: &str = include_str!("../../../../../crates/ehviewer-net/test_data/image_limits.html");

const PAGE: &[u8] = include_bytes!("../../../../../test_data/reader/page.png");
const FUNDS: &str = "<p>Available: 1,234 Credits</p><p>Available: 56 kGP</p>";
const IDENTITY: [&str; 2] = [
    "ipb_member_id=1; Domain=.e-hentai.org; Path=/",
    "ipb_pass_hash=2; Domain=.e-hentai.org; Path=/",
];

struct Rig {
    shell: Arc<Shell>,
    notices: Receiver<Notice>,
    server: Server,
    runtime: tokio::runtime::Runtime,
    services: Arc<Services>,
    _root: tempfile::TempDir,
}

/// A shell over services whose site is a loopback server that lists
/// galleries, reports the image limits and refuses the rest.
fn rig(limits: impl Fn() -> Reply + Send + Sync + 'static, guest: bool) -> Rig {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(move |request| {
        let target = request.target.as_str();
        if target.starts_with("/home.php") {
            limits()
        } else if target == "/avatar.png" {
            Reply::ok(PAGE)
        } else if target.starts_with("/exchange.php") {
            Reply::ok(FUNDS)
        } else if target.starts_with("/?") || target == "/" {
            let listing = Reply::ok(LIST.replace("ir irr", "ir"));
            if guest {
                listing
            } else {
                IDENTITY
                    .iter()
                    .fold(listing, |reply, cookie| reply.with("Set-Cookie", cookie))
            }
        } else {
            Reply::status(404, "")
        }
    }));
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
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, None));
    Rig {
        shell,
        notices,
        server,
        runtime,
        services,
        _root: root,
    }
}

fn recorded(rig: &Rig, query: &str) {
    let searches = Env::searches(&*rig.services);
    rig.runtime.block_on(async {
        for _ in 0..10_000 {
            if searches
                .history(query.to_owned(), 10)
                .await
                .iter()
                .any(|recorded| recorded == query)
            {
                return;
            }
            tokio::task::yield_now().await;
        }
        panic!("{query} is not recorded");
    });
}

fn home() -> Reply {
    Reply::ok(HOME)
}

/// The search of the list once the site's first answer signed the account in.
fn open_signed_in(rig: &Rig) -> Arc<ListSearch> {
    let search = open(rig);
    shown(rig, &search, |snapshot| snapshot.account.signed_in);
    search
}

fn open(rig: &Rig) -> Arc<ListSearch> {
    let snapshot = until(&rig.shell, &rig.notices, |snapshot| {
        snapshot.phase == Phase::Ready && !snapshot.stack.is_empty()
    });
    ListSearch::open(&rig.shell, snapshot.stack.last().unwrap().id)
}

fn shown(
    rig: &Rig,
    search: &ListSearch,
    done: impl Fn(&ListSearchSnapshot) -> bool,
) -> ListSearchSnapshot {
    loop {
        if let Some(snapshot) = search.snapshot()
            && done(&snapshot)
        {
            return snapshot;
        }
        rig.notices
            .recv_timeout(PATIENCE)
            .unwrap_or_else(|_| panic!("nothing changed: {:?}", search.snapshot()));
    }
}

#[test]
fn the_search_shows_its_bar_filter_and_sheet_with_texts() {
    let rig = rig(home, false);
    let search = open(&rig);
    let snapshot = shown(&rig, &search, |snapshot| snapshot.account.signed_in);
    assert!(!snapshot.bar.expanded);
    assert_eq!(snapshot.bar.quick_search_text, "Quick search");
    let labels: Vec<_> = snapshot
        .filter
        .categories
        .iter()
        .map(|chip| chip.label.as_str())
        .collect();
    assert_eq!(labels.len(), 10);
    assert!(snapshot.filter.categories.iter().all(|chip| chip.selected));
    assert_eq!(snapshot.filter.languages.label, "Language");
    assert_eq!(snapshot.filter.languages.items.len(), 15);
    assert_eq!(snapshot.filter.languages.items[0], "Any");
    assert_eq!(snapshot.filter.languages.items[1], "english");
    assert_eq!(snapshot.filter.languages.selected, 0);
    assert_eq!(snapshot.filter.ratings.label, "Minimum Rating");
    assert_eq!(snapshot.filter.ratings.items[1], "2 stars");
    assert_eq!(snapshot.filter.pages_text, "Pages");
    assert!(!snapshot.filter.pages_selected);
    assert_eq!(snapshot.filter.advanced.len(), 5);
    assert_eq!(snapshot.filter.advanced[0].label, "Expunged");
    assert_eq!(
        snapshot.filter.advanced[2].label,
        "Disable default filters for:Language"
    );
    assert_eq!(snapshot.quick.title, "Quick search");
    assert_eq!(snapshot.quick.help_text, "README");
    assert!(snapshot.dialog.is_none());
    assert!(snapshot.notice.is_none());
    assert!(snapshot.account.signed_in);
    assert!(ListSearch::open(&rig.shell, u64::MAX).snapshot().is_none());
}

#[test]
fn the_filter_changes_are_shown_and_stored() {
    let rig = rig(home, false);
    let search = open(&rig);
    search.toggle_category(2);
    search.toggle_category(1 << 20);
    let snapshot = search.snapshot().unwrap();
    assert!(!snapshot.filter.categories[0].selected || snapshot.filter.categories.len() == 10);
    assert_eq!(
        snapshot
            .filter
            .categories
            .iter()
            .filter(|chip| chip.selected)
            .count(),
        9
    );
    search.set_language(1);
    search.set_rating(2);
    search.toggle_advanced(AdvancedOption::OnlyWithTorrents);
    search.toggle_advanced(AdvancedOption::DisableTagFilter);
    let snapshot = search.snapshot().unwrap();
    assert_eq!(snapshot.filter.languages.selected, 2);
    assert_eq!(snapshot.filter.ratings.selected, 2);
    let on: Vec<_> = snapshot
        .filter
        .advanced
        .iter()
        .filter(|choice| choice.selected)
        .map(|choice| choice.option)
        .collect();
    assert_eq!(
        on,
        [
            AdvancedOption::OnlyWithTorrents,
            AdvancedOption::DisableTagFilter
        ]
    );
}

#[test]
fn the_page_range_dialog_checks_what_it_is_given() {
    let rig = rig(home, false);
    let search = open(&rig);
    search.open_page_range();
    let Some(SearchDialog::PageRange {
        title,
        from,
        to,
        between,
        error,
        ..
    }) = search.snapshot().unwrap().dialog
    else {
        panic!("the dialog is not open");
    };
    assert_eq!(
        (title.as_str(), from, to, between.as_str()),
        ("Pages", 0, 0, "to")
    );
    assert!(error.is_none());

    search.edit_page_range(0, 5);
    search.submit_page_range();
    let Some(SearchDialog::PageRange { error, .. }) = search.snapshot().unwrap().dialog else {
        panic!("a refused range closes the dialog");
    };
    assert_eq!(
        error.as_deref(),
        Some("The page range maximum cannot be below 10")
    );
    search.edit_page_range(100, 150);
    let Some(SearchDialog::PageRange { error, .. }) = search.snapshot().unwrap().dialog else {
        panic!("the dialog closed");
    };
    assert_eq!(error.as_deref(), Some("The page range is too narrow"));
    search.edit_page_range(10, 200);
    search.submit_page_range();
    let snapshot = search.snapshot().unwrap();
    assert!(snapshot.dialog.is_none());
    assert_eq!(snapshot.filter.pages_text, "10 - 200 P");
    assert!(snapshot.filter.pages_selected);

    search.open_page_range();
    search.cancel_dialog();
    assert!(search.snapshot().unwrap().dialog.is_none());
}

#[test]
fn a_typed_link_is_suggested_and_opens_its_gallery() {
    let rig = rig(home, false);
    let search = open(&rig);
    let bar = EntrySearch::open(&rig.shell, search_entry(&rig));
    bar.set_expanded(true);
    assert!(search.snapshot().unwrap().bar.expanded);
    bar.set_text("https://e-hentai.org/g/123/abcdef0123/");
    let snapshot = shown(&rig, &search, |snapshot| {
        !snapshot.bar.suggestions.is_empty()
    });
    assert_eq!(snapshot.bar.text, "https://e-hentai.org/g/123/abcdef0123/");
    let row = &snapshot.bar.suggestions[0];
    assert_eq!(row.source, SuggestionSource::OpenGallery);
    assert_eq!(row.keyword, "Open the gallery");
    bar.tap_suggestion(0);
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 2);
    assert!(matches!(
        after.stack[1].destination,
        Destination::GalleryDetail { gid: 123, .. }
    ));
}

#[test]
fn a_submitted_search_is_recorded_and_its_history_can_be_deleted() {
    let rig = rig(home, false);
    let search = open(&rig);
    let bar = EntrySearch::open(&rig.shell, search_entry(&rig));
    bar.set_expanded(true);
    bar.submit("rustacean");
    until(&rig.shell, &rig.notices, |shell| {
        shell.stack.len() == 2 || shell.stack.len() == 1
    });
    recorded(&rig, "rustacean");
    bar.set_expanded(true);
    bar.set_text("rust");
    let snapshot = shown(&rig, &search, |snapshot| {
        snapshot
            .bar
            .suggestions
            .iter()
            .any(|row| row.source == SuggestionSource::History)
    });
    let row = snapshot
        .bar
        .suggestions
        .iter()
        .position(|row| row.source == SuggestionSource::History)
        .unwrap();
    let row = u32::try_from(row).unwrap();
    bar.delete_suggestion(row);
    let Some(SearchDialog::DeleteSearch { message, confirm }) = search.snapshot().unwrap().dialog
    else {
        panic!("the question is not asked");
    };
    assert_eq!(message, "Delete \"rustacean\" from search history?");
    assert_eq!(confirm, "Delete");
    bar.answer_delete(true);
    shown(&rig, &search, |snapshot| {
        snapshot.dialog.is_none()
            && snapshot
                .bar
                .suggestions
                .iter()
                .all(|row| row.source != SuggestionSource::History)
    });
}

#[test]
fn the_image_search_button_opens_the_screen_and_a_search_needs_an_image() {
    let rig = rig(home, false);
    let _search = open(&rig);
    let bar = EntrySearch::open(&rig.shell, search_entry(&rig));
    bar.open_image_search();
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 2);
    assert_eq!(after.stack[1].destination, Destination::ImageSearch);
    let screen = ImageSearchScreen::open(&rig.shell, after.stack[1].id);
    let snapshot = screen.snapshot().unwrap();
    assert_eq!(snapshot.heading, "Image Search");
    assert_eq!(snapshot.select_text, "Select image");
    assert!(snapshot.image.is_none() && snapshot.notice.is_none());
    screen.search();
    assert_eq!(
        screen.snapshot().unwrap().notice.as_deref(),
        Some("Please select image first")
    );
    screen.dismiss_notice();
    assert!(screen.snapshot().unwrap().notice.is_none());
    screen.select_image();
    assert!(
        ImageSearchScreen::open(&rig.shell, u64::MAX)
            .snapshot()
            .is_none()
    );
}

#[test]
fn the_quick_search_sheet_saves_names_reorders_and_deletes() {
    let rig = rig(home, false);
    let search = open(&rig);
    let list = super::super::GalleryList::open(&rig.shell, search_entry(&rig));
    loop {
        if list
            .snapshot(0)
            .is_some_and(|snapshot| !snapshot.items.is_empty())
        {
            break;
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
    }
    search.quick_sheet_shown();
    let snapshot = shown(&rig, &search, |snapshot| snapshot.quick.empty_tip.is_some());
    assert_eq!(snapshot.quick.rows, [] as [_; 0]);
    assert!(snapshot.quick.add_enabled);
    search.quick_help();
    let Some(SearchDialog::QuickHelp { title, message }) = search.snapshot().unwrap().dialog else {
        panic!("no help");
    };
    assert_eq!(title, "Quick search");
    assert!(message.contains("quick search"));
    search.cancel_dialog();

    search.quick_add(0);
    let Some(SearchDialog::QuickName { error, .. }) = shown(&rig, &search, |snapshot| {
        matches!(snapshot.dialog, Some(SearchDialog::QuickName { .. }))
    })
    .dialog
    else {
        panic!("no name dialog");
    };
    assert!(error.is_none());
    search.submit_quick_name("", true);
    let Some(SearchDialog::QuickName { error, .. }) = search.snapshot().unwrap().dialog else {
        panic!("closed on an empty name");
    };
    assert_eq!(error.as_deref(), Some("Name is empty"));
    search.submit_quick_name("first", true);
    let snapshot = shown(&rig, &search, |snapshot| snapshot.quick.rows.len() == 1);
    assert!(snapshot.dialog.is_none());

    search.quick_add(0);
    shown(&rig, &search, |snapshot| {
        snapshot.dialog.is_some() || snapshot.notice.is_some()
    });
    search.cancel_dialog();
    search.dismiss_notice();
    search.quick_add(0);
    search.submit_quick_name("second", false);
    search.cancel_dialog();
    search.quick_add(0);
    search.submit_quick_name("first", true);
    search.cancel_dialog();

    search.quick_moved(0, 5);
    search.quick_swiped(9);
    search.quick_swiped(0);
    let Some(SearchDialog::DeleteQuick { message, .. }) = search.snapshot().unwrap().dialog else {
        panic!("no question");
    };
    assert!(message.contains("first"));
    search.answer_quick_delete(false);
    search.quick_swiped(0);
    search.answer_quick_delete(true);
    shown(&rig, &search, |snapshot| snapshot.quick.rows.is_empty());
    search.quick_tapped(0);
}

fn search_entry(rig: &Rig) -> u64 {
    rig.shell.snapshot().stack.last().unwrap().id
}

#[test]
fn a_signed_in_tap_shows_the_limits_and_resets_them() {
    let rig = rig(home, false);
    let search = open_signed_in(&rig);
    let account = EntryAccount::open(&rig.shell, search_entry(&rig));
    account.tapped();
    let snapshot = shown(&rig, &search, |snapshot| {
        matches!(
            snapshot.account.dialog,
            Some(AccountDialog::Limits {
                body: LimitsBody::Loaded { .. },
                ..
            })
        )
    });
    let Some(AccountDialog::Limits { title, body }) = snapshot.account.dialog else {
        unreachable!();
    };
    assert_eq!(title, "Image Limits");
    let LimitsBody::Loaded {
        meter,
        summary,
        funds_text,
        reset,
        refreshing,
        ..
    } = body
    else {
        unreachable!();
    };
    assert!(meter.is_some_and(|meter| (meter - 0.2468).abs() < 0.001));
    assert!(matches!(
        summary,
        LimitsSummary::Count {
            current: 1234,
            maximum: 5000,
            ..
        }
    ));
    assert_eq!(funds_text, "Current Funds:");
    assert!(!refreshing);
    assert_eq!(reset.unwrap().text, "Spend 12345 GP to reset");
    account.reset_limits();
    account.dismiss_notice();
    // The limits are read again once the site has taken the payment.
    let methods = || {
        let requests = rig.server.under("/home.php");
        requests
            .into_iter()
            .map(|request| request.method)
            .collect::<Vec<_>>()
    };
    shown(&rig, &search, |snapshot| {
        let refreshed = matches!(
            snapshot.account.dialog,
            Some(AccountDialog::Limits {
                body: LimitsBody::Loaded {
                    refreshing: false,
                    ..
                },
                ..
            })
        );
        refreshed && methods() == ["GET", "POST", "GET"]
    });
    account.dismiss_dialog();
    assert!(search.snapshot().unwrap().account.dialog.is_none());
}

#[test]
fn limits_the_site_does_not_give_show_their_failure() {
    let rig = rig(|| Reply::status(500, ""), false);
    let search = open_signed_in(&rig);
    let account = EntryAccount::open(&rig.shell, search_entry(&rig));
    account.tapped();
    let snapshot = shown(&rig, &search, |snapshot| {
        matches!(
            snapshot.account.dialog,
            Some(AccountDialog::Limits {
                body: LimitsBody::Failed { .. },
                ..
            })
        )
    });
    assert!(snapshot.account.dialog.is_some());
}

#[test]
fn a_guest_is_asked_to_sign_in_and_signs_out_to_the_sign_in_screen() {
    let rig = rig(home, true);
    let search = open(&rig);
    let account = EntryAccount::open(&rig.shell, search_entry(&rig));
    let snapshot = search.snapshot().unwrap();
    assert!(!snapshot.account.signed_in);
    assert!(snapshot.account.avatar.is_none());
    account.tapped();
    let Some(AccountDialog::SignIn { message, confirm }) =
        search.snapshot().unwrap().account.dialog
    else {
        panic!("no question");
    };
    assert_ne!(message, "");
    assert_eq!(confirm, "Sign in");
    account.sign_in_confirmed();
    until(&rig.shell, &rig.notices, |shell| {
        shell
            .stack
            .iter()
            .any(|entry| entry.destination == Destination::SignIn)
    });
}

struct Listener(std::sync::mpsc::Sender<Result<PixelBuffer, ImageFailure>>);

impl ImageListener for Listener {
    fn loaded(&self, image: PixelBuffer) {
        self.0.send(Ok(image)).unwrap();
    }

    fn failed(&self, failure: ImageFailure) {
        self.0.send(Err(failure)).unwrap();
    }
}

#[test]
fn a_picture_at_an_address_loads_as_pixels_and_a_missing_one_fails() {
    let rig = rig(home, false);
    let _ = open(&rig);
    let images = rig.shell.images();
    let (sender, receiver) = std::sync::mpsc::channel();
    let _ticket = images.request_picture(
        format!("{}/avatar.png", rig.server.origin()),
        Box::new(Listener(sender.clone())),
    );
    let image = receiver.recv_timeout(PATIENCE).unwrap().unwrap();
    assert_eq!((image.width, image.height), (32, 48));
    let _ticket = images.request_picture(
        format!("{}/missing.png", rig.server.origin()),
        Box::new(Listener(sender)),
    );
    let failure = receiver.recv_timeout(PATIENCE).unwrap().unwrap_err();
    assert!(matches!(failure, ImageFailure::Failed { .. }));
}
