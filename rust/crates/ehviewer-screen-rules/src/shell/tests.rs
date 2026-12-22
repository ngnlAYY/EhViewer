use super::clipboard::ClipboardSnapshot;
use super::intent::{Intent, Shared, Uri};
use super::snackbar::{Duration, Message, Snackbar, SnackbarResult};
use super::{Action, CLIPBOARD_READ_DELAY_MS, Config, Effect, Error, Platform, Setup, State};
use ehviewer_domain::destination::{Destination, DrawerItem, GalleryRef, Links, PageRef, Screen};
use ehviewer_domain::system_bars::{BarsAction, BarsEffect};

/// Links whose lists are strings: a URL containing `/list` is a list, `g/<gid>/<token>`
/// a detail and `s/<token>/<gid>-<page>` a page; strict matching needs `https://`.
pub(crate) struct FakeLinks;

impl Links for FakeLinks {
    type List = String;

    fn list(&self, url: &str) -> Option<String> {
        url.contains("/list").then(|| url.to_owned())
    }

    fn detail(&self, url: &str, strict: bool) -> Option<GalleryRef> {
        if strict && !url.starts_with("https://") {
            return None;
        }
        let rest = &url[url.find("g/")? + 2..];
        let mut parts = rest.split('/');
        let gid = parts.next()?.parse().ok()?;
        let token = parts.next()?.get(..10)?.to_owned();
        Some(GalleryRef { gid, token })
    }

    fn page(&self, url: &str, strict: bool) -> Option<PageRef> {
        if strict && !url.starts_with("https://") {
            return None;
        }
        let rest = &url[url.find("s/")? + 2..];
        let (token, numbers) = rest.split_once('/')?;
        let (gid, page) = numbers.split_once('-')?;
        Some(PageRef {
            gid: gid.parse().ok()?,
            token: token.to_owned(),
            page_index: page.parse::<i32>().ok()? - 1,
        })
    }

    fn keyword_list(&self, keyword: &str) -> String {
        format!("keyword:{keyword}")
    }

    fn image_search_list(&self, hash: &str) -> String {
        format!("image:{hash}")
    }
}

pub(crate) const PLATFORM: Platform = Platform {
    at_least_r: true,
    at_least_q: true,
    at_least_s: true,
};

pub(crate) const CONFIG: Config = Config {
    need_sign_in: false,
    launch_page: 0,
    has_network: true,
    benchmark: false,
    authentication_supported: false,
    app_link_verify_tip_shown: true,
    metered_warning: false,
    platform: PLATFORM,
};

pub(crate) type Effects = Vec<Effect<String>>;

pub(crate) fn created(config: Config) -> State {
    State::create(config, None, Intent::Main).unwrap().0
}

pub(crate) fn run(state: &mut State, action: Action) -> Effects {
    state.update(&FakeLinks, action)
}

pub(crate) fn composed(config: Config) -> State {
    let mut state = created(config);
    run(&mut state, Action::Initialized);
    state
}

pub(crate) fn navigate(destination: Destination<String>) -> Effect<String> {
    Effect::Navigate {
        destination,
        single_top: false,
    }
}

pub(crate) fn detail(gid: i64, token: &str) -> Destination<String> {
    Destination::GalleryDetail {
        gid,
        token: token.to_owned(),
        page: 0,
    }
}

fn snapshot(text: Option<&str>) -> ClipboardSnapshot {
    ClipboardSnapshot {
        url_confidence: None,
        first_item_text: text.map(str::to_owned),
    }
}

fn read(state: &mut State, text: Option<&str>, stored_hash: i32) -> Effects {
    run(
        state,
        Action::ClipboardRead {
            snapshot: snapshot(text),
            stored_hash,
        },
    )
}

#[test]
fn the_start_destination_follows_sign_in_network_and_launch_page() {
    let start = |config: Config| {
        State::create(config, None, Intent::Main)
            .map(|(state, _)| state.start_destination::<String>())
    };
    assert_eq!(
        start(Config {
            need_sign_in: true,
            launch_page: 99,
            ..CONFIG
        }),
        Ok(Destination::SignIn)
    );
    assert_eq!(
        start(Config {
            launch_page: 3,
            ..CONFIG
        }),
        Ok(Destination::Toplist)
    );
    assert_eq!(
        start(Config {
            has_network: false,
            launch_page: 99,
            ..CONFIG
        }),
        Ok(Destination::Downloads)
    );
    assert_eq!(
        start(Config {
            launch_page: 8,
            ..CONFIG
        }),
        Err(Error::LaunchPageOutOfRange(8))
    );
    assert_eq!(
        start(Config {
            launch_page: -1,
            ..CONFIG
        }),
        Err(Error::LaunchPageOutOfRange(-1))
    );
}

#[test]
fn a_new_shell_is_on_its_start_destination_and_a_restored_one_on_the_restored_destination() {
    assert_eq!(created(CONFIG).current(), Screen::HomePage);
    assert_eq!(
        created(Config {
            need_sign_in: true,
            ..CONFIG
        })
        .current(),
        Screen::SignIn
    );
    let (restored, _) = State::create(CONFIG, Some(Screen::History), Intent::Main).unwrap();
    assert_eq!(restored.current(), Screen::History);
}

#[test]
fn creation_enables_edge_to_edge_and_clears_the_layout_stable_flag_before_api_30() {
    let (_, setup) = State::create(CONFIG, None, Intent::Main).unwrap();
    assert_eq!(setup, vec![Setup::EnableEdgeToEdge]);
    let old = Config {
        platform: Platform {
            at_least_r: false,
            ..PLATFORM
        },
        ..CONFIG
    };
    let (_, setup) = State::create(old, None, Intent::Main).unwrap();
    assert_eq!(
        setup,
        vec![Setup::EnableEdgeToEdge, Setup::ClearLayoutStableFlag]
    );
}

#[test]
fn the_launch_intent_is_handled_once_the_content_composes_unless_the_launch_restores() {
    let intent = Intent::Send(Shared::Text(Some("cats".to_owned())));
    let (mut fresh, _) = State::create(CONFIG, None, intent.clone()).unwrap();
    assert!(fresh.view().splash_visible);
    let effects = run(&mut fresh, Action::Initialized);
    assert!(!fresh.view().splash_visible);
    assert!(effects.contains(&navigate(Destination::GalleryList(
        "keyword:cats".to_owned()
    ))));

    let (mut restored, _) = State::create(CONFIG, Some(Screen::Settings), intent).unwrap();
    let effects = run(&mut restored, Action::Initialized);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Navigate { .. }))
    );
}

#[test]
fn initialization_starts_the_checks_the_secure_screen_and_the_intents_in_order() {
    let mut state = created(Config {
        metered_warning: true,
        ..CONFIG
    });
    run(
        &mut state,
        Action::NewIntent(Intent::StartDownloadScene {
            clear_download_service: false,
        }),
    );
    let effects = run(&mut state, Action::Initialized);
    assert_eq!(
        effects,
        vec![
            Effect::CheckDownloadLocation,
            Effect::ObserveSecureScreen,
            navigate(Destination::Downloads),
            Effect::QueryMeteredNetwork,
        ]
    );
    assert_eq!(run(&mut state, Action::Initialized), [] as [_; 0]);
}

#[test]
fn a_benchmark_build_skips_the_startup_checks() {
    let mut state = created(Config {
        benchmark: true,
        ..CONFIG
    });
    assert_eq!(
        run(&mut state, Action::Initialized),
        vec![Effect::ObserveSecureScreen]
    );
}

#[test]
fn only_the_newest_four_intents_wait_for_the_collector() {
    let mut state = created(CONFIG);
    for keyword in ["a", "b", "c", "d", "e"] {
        let effects = run(
            &mut state,
            Action::NewIntent(Intent::Send(Shared::Text(Some(keyword.to_owned())))),
        );
        assert_eq!(effects, [] as [_; 0]);
    }
    let effects = run(&mut state, Action::Initialized);
    let lists: Vec<_> = effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Navigate {
                destination: Destination::GalleryList(list),
                ..
            } => Some(list),
            _ => None,
        })
        .collect();
    assert_eq!(lists, ["keyword:b", "keyword:c", "keyword:d", "keyword:e"]);
}

#[test]
fn the_secure_screen_setting_marks_the_window() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, Action::SecureScreenSetting(true)),
        vec![Effect::SetSecureScreen(true)]
    );
}

#[test]
fn the_drawer_selects_the_item_of_the_current_screen() {
    let mut state = created(CONFIG);
    let selected = |state: &State| -> Vec<DrawerItem> {
        state
            .view()
            .drawer_items
            .iter()
            .filter(|entry| entry.selected)
            .map(|entry| entry.item)
            .collect()
    };
    assert_eq!(selected(&state), [DrawerItem::HomePage]);
    run(&mut state, Action::DestinationChanged(Screen::Downloads));
    assert_eq!(selected(&state), [DrawerItem::Downloads]);
    run(
        &mut state,
        Action::DestinationChanged(Screen::GalleryDetail),
    );
    assert_eq!(selected(&state), [] as [_; 0]);
    assert_eq!(
        state.view().drawer_items.map(|entry| entry.item),
        DrawerItem::ALL
    );
}

#[test]
fn clicking_a_drawer_item_navigates_and_closes_the_drawer() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, Action::ItemClicked(DrawerItem::Favourites)),
        vec![navigate(Destination::Favourites), Effect::CloseNavDrawer]
    );
}

#[test]
fn drawer_gestures_follow_the_registrations_and_the_side_sheet() {
    let mut state = created(CONFIG);
    let view = state.view();
    assert!(
        !view.drawer_enabled && !view.nav_gestures_enabled && !view.side_sheet_gestures_enabled
    );

    run(&mut state, Action::DrawerHandleAdded(7));
    run(&mut state, Action::DrawerHandleAdded(7));
    assert!(state.view().nav_gestures_enabled);
    run(&mut state, Action::DrawerHandleRemoved(7));
    assert!(state.drawer_enabled());
    run(&mut state, Action::DrawerHandleRemoved(9));
    assert!(state.drawer_enabled());

    run(&mut state, Action::SideSheetContentAdded(1));
    run(&mut state, Action::SideSheetContentAdded(2));
    assert!(state.view().side_sheet_gestures_enabled);
    run(&mut state, Action::SideSheetSettled { open: true });
    assert!(!state.view().nav_gestures_enabled);
    run(&mut state, Action::NavDrawerSettled { open: true });
    assert!(state.view().nav_gestures_enabled);
    run(&mut state, Action::NavDrawerSettled { open: false });
    run(&mut state, Action::SideSheetSettled { open: false });
    run(&mut state, Action::DrawerHandleRemoved(7));
    assert!(!state.view().nav_gestures_enabled && !state.view().side_sheet_gestures_enabled);
    run(&mut state, Action::SideSheetContentRemoved(2));
    run(&mut state, Action::SideSheetContentRemoved(5));
    run(&mut state, Action::SideSheetContentRemoved(1));
    run(&mut state, Action::DrawerHandleAdded(1));
    assert!(!state.view().side_sheet_gestures_enabled);
}

#[test]
fn back_goes_to_the_drawer_then_the_side_sheet_then_the_screen_then_the_stack() {
    let mut state = created(CONFIG);
    let back = |state: &mut State, screen_handles_back, can_pop| {
        run(
            state,
            Action::BackPressed {
                screen_handles_back,
                can_pop,
            },
        )
    };
    assert_eq!(
        back(&mut state, false, false),
        vec![Effect::LetSystemHandleBack]
    );
    assert_eq!(back(&mut state, false, true), vec![Effect::PopBackStack]);
    assert_eq!(back(&mut state, true, true), [] as [_; 0]);
    run(&mut state, Action::SideSheetSettled { open: true });
    assert_eq!(back(&mut state, true, true), vec![Effect::CloseSideSheet]);
    run(&mut state, Action::NavDrawerSettled { open: true });
    assert_eq!(back(&mut state, true, true), vec![Effect::CloseNavDrawer]);
}

#[test]
fn the_snackbar_padding_follows_the_measured_host() {
    let mut state = created(CONFIG);
    assert!(state.view().snackbar_padding_dp.abs() < f32::EPSILON);
    run(&mut state, Action::SnackbarHostMeasured { height_dp: 48.0 });
    assert!((state.view().snackbar_padding_dp - 48.0).abs() < f32::EPSILON);
}

#[test]
fn the_lock_overlay_shows_once_composed_when_the_device_can_authenticate() {
    let config = Config {
        authentication_supported: true,
        ..CONFIG
    };
    let mut state = created(config);
    assert!(!state.view().lock_overlay);
    run(&mut state, Action::Initialized);
    assert!(state.view().lock_overlay);
    assert!(!composed(CONFIG).view().lock_overlay);
}

#[test]
fn system_bar_actions_change_the_bars() {
    let mut state = created(CONFIG);
    assert_eq!(
        run(
            &mut state,
            Action::SystemBars(BarsAction::SetSystemBarsVisible(false))
        ),
        vec![
            Effect::SystemBars(BarsEffect::HideStatusBar),
            Effect::SystemBars(BarsEffect::HideNavigationBar)
        ]
    );
    run(
        &mut state,
        Action::SystemBars(BarsAction::Observed {
            status: true,
            navigation: true,
        }),
    );
    let bars = state.view().system_bars;
    assert!(bars.status_visible() && bars.navigation_visible());
}

#[test]
fn tips_show_one_snackbar_that_replaces_the_previous_tip() {
    let mut state = composed(CONFIG);
    let tip = |message: &str| Action::Tip {
        message: message.to_owned(),
        use_toast: false,
    };
    let first = Snackbar::plain(Message::Tip("one".to_owned()));
    assert_eq!(
        run(&mut state, tip("one")),
        vec![Effect::ShowSnackbar(first.clone())]
    );
    assert_eq!(state.view().snackbar, Some(first));
    let second = Snackbar::plain(Message::Tip("two".to_owned()));
    assert_eq!(
        run(&mut state, tip("two")),
        vec![Effect::DismissSnackbar, Effect::ShowSnackbar(second)]
    );
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::Dismissed)
        ),
        [] as [_; 0]
    );
    assert_eq!(state.view().snackbar, None);
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::Dismissed)
        ),
        [] as [_; 0]
    );
}

#[test]
fn a_tip_before_the_content_composes_is_dropped_and_a_toast_always_shows() {
    let mut state = created(CONFIG);
    let tip = Action::Tip {
        message: "early".to_owned(),
        use_toast: false,
    };
    assert_eq!(run(&mut state, tip), [] as [_; 0]);
    assert_eq!(
        run(
            &mut state,
            Action::Tip {
                message: "now".to_owned(),
                use_toast: true,
            }
        ),
        vec![Effect::ShowToast("now".to_owned())]
    );
}

#[test]
fn snackbars_show_in_order_and_a_queued_tip_leaves_without_a_dismissal() {
    let mut state = composed(Config {
        has_network: false,
        ..CONFIG
    });
    run(&mut state, Action::DownloadLocationChecked { valid: true });
    assert_eq!(
        state.view().snackbar,
        Some(Snackbar::plain(Message::NoNetwork))
    );
    let tip = |message: &str| Action::Tip {
        message: message.to_owned(),
        use_toast: false,
    };
    assert_eq!(run(&mut state, tip("a")), [] as [_; 0]);
    assert_eq!(run(&mut state, tip("b")), [] as [_; 0]);
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::Dismissed)
        ),
        vec![Effect::ShowSnackbar(Snackbar::plain(Message::Tip(
            "b".to_owned()
        )))]
    );
}

#[test]
fn the_metered_warning_offers_the_connectivity_panel_from_api_29() {
    let mut state = composed(Config {
        metered_warning: true,
        ..CONFIG
    });
    let warning = Snackbar {
        message: Message::MeteredNetwork,
        action: true,
        dismiss_action: true,
        duration: Duration::Indefinite,
    };
    assert_eq!(
        run(&mut state, Action::MeteredNetworkRead(true)),
        vec![Effect::ShowSnackbar(warning)]
    );
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::ActionPerformed)
        ),
        vec![Effect::OpenInternetPanel]
    );
}

#[test]
fn the_metered_warning_is_a_plain_snackbar_before_api_29_and_silent_on_an_unmetered_network() {
    let mut state = composed(Config {
        metered_warning: true,
        platform: Platform {
            at_least_q: false,
            ..PLATFORM
        },
        ..CONFIG
    });
    assert_eq!(
        run(&mut state, Action::MeteredNetworkRead(true)),
        vec![Effect::ShowSnackbar(Snackbar::plain(
            Message::MeteredNetwork
        ))]
    );
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::Dismissed)
        ),
        [] as [_; 0]
    );

    let mut quiet = composed(Config {
        metered_warning: true,
        ..CONFIG
    });
    assert_eq!(
        run(&mut quiet, Action::MeteredNetworkRead(false)),
        [] as [_; 0]
    );
    assert_eq!(
        run(&mut quiet, Action::MeteredNetworkRead(true)),
        [] as [_; 0]
    );
}

#[test]
fn switching_the_metered_warning_checks_the_network_and_removes_its_snackbar() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, Action::MeteredNetworkRead(true)),
        [] as [_; 0]
    );
    assert_eq!(
        run(&mut state, Action::MeteredWarningChanged(false)),
        [] as [_; 0]
    );
    assert_eq!(
        run(&mut state, Action::MeteredWarningChanged(true)),
        vec![Effect::QueryMeteredNetwork]
    );
    run(&mut state, Action::MeteredNetworkRead(true));
    assert_eq!(
        run(&mut state, Action::MeteredWarningChanged(false)),
        vec![Effect::DismissSnackbar]
    );
    assert_eq!(state.view().snackbar, None);

    let mut early = created(CONFIG);
    assert_eq!(
        run(&mut early, Action::MeteredWarningChanged(true)),
        [] as [_; 0]
    );
    assert_eq!(
        run(&mut early, Action::Initialized).last(),
        Some(&Effect::QueryMeteredNetwork)
    );
}

#[test]
fn a_resume_reads_the_clipboard_after_the_delay_and_a_pause_cancels_the_read() {
    let mut state = created(CONFIG);
    assert_eq!(run(&mut state, Action::Resumed), [] as [_; 0]);
    run(&mut state, Action::Initialized);
    let schedule = Effect::ScheduleClipboardRead {
        delay_ms: CLIPBOARD_READ_DELAY_MS,
    };
    assert_eq!(run(&mut state, Action::Resumed), vec![schedule.clone()]);
    assert_eq!(run(&mut state, Action::Resumed), [] as [_; 0]);
    assert_eq!(
        run(&mut state, Action::Paused),
        vec![Effect::CancelClipboardRead]
    );
    assert_eq!(run(&mut state, Action::Paused), [] as [_; 0]);
    assert_eq!(run(&mut state, Action::Resumed), vec![schedule]);
}

#[test]
fn an_unknown_or_unchanged_clipboard_text_stores_its_hash_and_offers_nothing() {
    let mut state = composed(CONFIG);
    assert_eq!(read(&mut state, Some("g/1/aaaaaaaaaa"), 0), [] as [_; 0]);
    run(&mut state, Action::Resumed);
    assert_eq!(
        read(&mut state, Some("hello"), 0),
        vec![Effect::StoreClipboardHash(99_162_322)]
    );
    run(&mut state, Action::Resumed);
    let hash = super::clipboard::text_hash("g/1/aaaaaaaaaa");
    assert_eq!(
        read(&mut state, Some("g/1/aaaaaaaaaa"), hash),
        vec![Effect::StoreClipboardHash(hash)]
    );
    run(&mut state, Action::Resumed);
    assert_eq!(
        read(&mut state, None, 5),
        vec![Effect::StoreClipboardHash(3_392_903)]
    );
    run(&mut state, Action::Resumed);
    assert_eq!(
        read(&mut state, Some(""), 5),
        vec![Effect::StoreClipboardHash(0)]
    );
    run(&mut state, Action::Resumed);
    let not_a_url = ClipboardSnapshot {
        url_confidence: Some(0.0),
        first_item_text: Some("g/1/aaaaaaaaaa".to_owned()),
    };
    assert_eq!(
        run(
            &mut state,
            Action::ClipboardRead {
                snapshot: not_a_url,
                stored_hash: 5
            }
        ),
        vec![Effect::StoreClipboardHash(0)]
    );
}

#[test]
fn a_gallery_url_on_the_clipboard_offers_it_and_the_action_opens_it() {
    let mut state = composed(CONFIG);
    run(&mut state, Action::Resumed);
    let offer = Snackbar::with_action(Message::ClipboardGalleryUrl);
    assert_eq!(
        read(&mut state, Some("g/7/bbbbbbbbbb"), 1),
        vec![Effect::ShowSnackbar(offer)]
    );
    let hash = super::clipboard::text_hash("g/7/bbbbbbbbbb");
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::ActionPerformed)
        ),
        vec![
            navigate(detail(7, "bbbbbbbbbb")),
            Effect::StoreClipboardHash(hash)
        ]
    );
    assert_eq!(read(&mut state, Some("g/7/bbbbbbbbbb"), 1), [] as [_; 0]);
}

#[test]
fn a_dismissed_clipboard_offer_stores_the_hash_and_a_reader_page_wins_over_a_detail() {
    let mut state = composed(CONFIG);
    run(&mut state, Action::Resumed);
    let text = "g/7/bbbbbbbbbb s/cccccccccc/7-3";
    read(&mut state, Some(text), 1);
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::Dismissed)
        ),
        vec![Effect::StoreClipboardHash(super::clipboard::text_hash(
            text
        ))]
    );
    run(&mut state, Action::Resumed);
    read(&mut state, Some(text), 1);
    let effects = run(
        &mut state,
        Action::SnackbarFinished(SnackbarResult::ActionPerformed),
    );
    assert_eq!(
        effects[0],
        navigate(Destination::Progress {
            gid: 7,
            page_token: "cccccccccc".to_owned(),
            page_index: 2,
        })
    );
}

#[test]
fn pausing_during_the_offer_dismisses_it_without_storing_the_hash() {
    let mut state = composed(CONFIG);
    run(&mut state, Action::Resumed);
    read(&mut state, Some("g/7/bbbbbbbbbb"), 1);
    assert_eq!(
        run(&mut state, Action::Paused),
        vec![Effect::DismissSnackbar]
    );
    assert_eq!(state.view().snackbar, None);
}

#[test]
fn pausing_while_an_offer_waits_behind_another_snackbar_removes_only_the_offer() {
    let mut state = composed(Config {
        has_network: false,
        ..CONFIG
    });
    run(&mut state, Action::DownloadLocationChecked { valid: true });
    run(&mut state, Action::Resumed);
    read(&mut state, Some("g/7/bbbbbbbbbb"), 1);
    assert_eq!(run(&mut state, Action::Paused), [] as [_; 0]);
    assert_eq!(
        run(
            &mut state,
            Action::SnackbarFinished(SnackbarResult::Dismissed)
        ),
        Vec::new()
    );
}

#[test]
fn a_clipboard_read_that_nobody_waits_for_is_ignored() {
    let mut state = composed(CONFIG);
    assert_eq!(read(&mut state, Some("hello"), 0), [] as [_; 0]);
}

#[test]
fn a_file_view_intent_opens_the_reader_on_top() {
    let mut state = composed(CONFIG);
    let effects = run(
        &mut state,
        Action::NewIntent(Intent::View(Some(Uri::File {
            path: "/a.cbz".to_owned(),
        }))),
    );
    assert_eq!(
        effects,
        vec![Effect::Navigate {
            destination: Destination::ReaderArchive {
                source: "/a.cbz".to_owned()
            },
            single_top: true,
        }]
    );
}

#[test]
fn signing_in_lifts_the_start_gate_and_the_drawer_reports_its_state() {
    let (mut state, _) = State::create(
        Config {
            need_sign_in: true,
            launch_page: 3,
            ..CONFIG
        },
        None,
        Intent::Main,
    )
    .unwrap();
    assert_eq!(state.start_destination::<String>(), Destination::SignIn);
    state.signed_in().unwrap();
    assert_eq!(state.start_destination::<String>(), Destination::Toplist);
    state.update(&FakeLinks, Action::NavDrawerSettled { open: true });
    assert!(state.nav_drawer_open());

    let (mut bad, _) = State::create(
        Config {
            need_sign_in: true,
            launch_page: 9,
            ..CONFIG
        },
        None,
        Intent::Main,
    )
    .unwrap();
    assert_eq!(bad.signed_in(), Err(Error::LaunchPageOutOfRange(9)));
    assert_eq!(bad.start_destination::<String>(), Destination::SignIn);
}
