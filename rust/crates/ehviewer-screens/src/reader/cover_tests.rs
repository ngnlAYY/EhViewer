//! The window while another screen covers the reader.

use std::sync::Arc;

use ehviewer_domain::reader_options::Orientation;
use ehviewer_domain::system_bars::{BarsBehavior, BarsEffect};
use ehviewer_effects::request::Request;
use ehviewer_effects::window::Brightness;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::testing::CONFIG;
use tokio::sync::oneshot;

use super::tests::{context, reading, target};
use super::{Choice, Flag, ReaderModel, Setting};
use crate::env::{Failure, Opened};
use crate::factory::Screens;
use crate::navigator::{Model as _, Navigator, SavedEntry, SavedStack, Target};
use crate::testing::{Host, gallery, loader, opened, settle};

type Answer = oneshot::Sender<Result<Opened, Failure>>;

/// The window requests since the first `since` requests.
fn window(host: &Host, since: usize) -> Vec<Request> {
    let mut requests = host.effects.requests().split_off(since);
    requests.retain(|request| {
        matches!(
            request,
            Request::HoldOrientation(_)
                | Request::ReleaseOrientation
                | Request::KeepScreenOn(_)
                | Request::SetBrightness(_)
                | Request::Bars(_)
        )
    });
    requests
}

fn count(host: &Host) -> usize {
    host.effects.requests().len()
}

/// What an open reader with the default settings sets.
fn applied() -> Vec<Request> {
    vec![
        Request::HoldOrientation(Orientation::Default),
        Request::KeepScreenOn(true),
        Request::SetBrightness(Brightness::System),
        Request::Bars(BarsEffect::SetBehavior(BarsBehavior::TransientBySwipe)),
        Request::Bars(BarsEffect::HideStatusBar),
        Request::Bars(BarsEffect::HideNavigationBar),
    ]
}

fn released() -> Vec<Request> {
    vec![
        Request::ReleaseOrientation,
        Request::KeepScreenOn(false),
        Request::SetBrightness(Brightness::System),
        Request::Bars(BarsEffect::ShowStatusBar),
        Request::Bars(BarsEffect::ShowNavigationBar),
        Request::Bars(BarsEffect::SetBehavior(BarsBehavior::Default)),
    ]
}

fn settings(host: &Host) {
    let mut settings = host.readers.settings.lock().unwrap();
    settings.apply(Setting::Choice(Choice::Orientation, 0));
    settings.apply(Setting::Flag(Flag::KeepScreenOn, true));
    settings.apply(Setting::Flag(Flag::CustomBrightness, false));
    settings.apply(Setting::Flag(Flag::Fullscreen, true));
}

async fn open(navigator: &mut Navigator, answer: Answer) {
    let (loader, _pages) = loader(3, Some(5), 0);
    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    navigator.pump();
}

fn start(host: &Arc<Host>, restored: Option<SavedStack>) -> Navigator {
    let (navigator, _) = Navigator::start(
        host.clone(),
        Box::new(Screens),
        host.take_events(),
        CONFIG,
        restored,
        Intent::Main,
    )
    .unwrap();
    navigator
}

fn restored(destinations: Vec<Target>) -> SavedStack {
    SavedStack::new(
        destinations
            .into_iter()
            .map(|destination| SavedEntry {
                id: None,
                destination,
                saved: None,
            })
            .collect(),
    )
}

#[tokio::test(start_paused = true)]
async fn a_covered_reader_leaves_the_window_alone_until_it_is_on_top_again() {
    let host = Host::new();
    settings(&host);
    let (mut model, _loader) = reading(&host, 3, 0).await;

    let before = count(&host);
    model.on_covered();
    assert_eq!(window(&host, before), released());

    // Covered again, a new activity and changes of what it holds: nothing.
    let before = count(&host);
    model.on_covered();
    model.on_attached();
    model.set(Setting::Choice(Choice::Orientation, 4));
    model.set(Setting::Flag(Flag::Fullscreen, true));
    model.toggle_bars();
    model.toggle_bars();
    assert_eq!(window(&host, before), []);

    let before = count(&host);
    model.on_resume();
    let mut expected = applied();
    expected[0] = Request::HoldOrientation(Orientation::LockedPortrait);
    assert_eq!(window(&host, before), expected);

    // Resumed without having been covered: it holds the window already.
    let before = count(&host);
    model.on_resume();
    assert_eq!(window(&host, before), []);
}

#[tokio::test(start_paused = true)]
async fn pages_that_open_while_covered_wait_for_the_top_to_take_the_window() {
    let host = Host::new();
    settings(&host);
    let (loader, _pages) = loader(3, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    model.on_covered();
    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    model.pump();
    assert!(!model.pages().is_empty());
    assert_eq!(window(&host, 0), []);

    model.on_resume();
    assert_eq!(window(&host, 0), applied());
}

#[tokio::test(start_paused = true)]
async fn a_covered_reader_that_goes_releases_nothing() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.on_covered();
    let before = count(&host);
    drop(model);
    assert_eq!(window(&host, before), []);
}

#[tokio::test(start_paused = true)]
async fn a_second_reader_gives_the_window_back_to_the_first() {
    let host = Host::new();
    settings(&host);
    let mut navigator = start(&host, Some(restored(vec![Target::History])));

    let first = host.readers.galleries.expect();
    navigator.navigate(target(0), false);
    open(&mut navigator, first).await;
    assert_eq!(window(&host, 0), applied());

    let second = host.readers.galleries.expect();
    let before = count(&host);
    navigator.navigate(target(1), false);
    assert_eq!(window(&host, before), released());
    let before = count(&host);
    open(&mut navigator, second).await;
    assert_eq!(window(&host, before), applied());

    // A new activity: only the reader on top sets its window.
    let before = count(&host);
    navigator.attached();
    assert_eq!(window(&host, before), applied());

    // Replacing the top reader leaves the one below covered.
    let third = host.readers.galleries.expect();
    let before = count(&host);
    navigator.navigate(target(2), true);
    assert_eq!(window(&host, before), released());
    open(&mut navigator, third).await;

    let before = count(&host);
    assert!(navigator.pop());
    assert_eq!(window(&host, before), [released(), applied()].concat());
}

#[tokio::test(start_paused = true)]
async fn a_screen_an_intent_opens_takes_the_window_from_the_reader() {
    let host = Host::new();
    settings(&host);
    let mut navigator = start(&host, Some(restored(vec![Target::History])));
    navigator.initialized();
    let answer = host.readers.galleries.expect();
    navigator.navigate(target(0), false);
    open(&mut navigator, answer).await;

    let before = count(&host);
    navigator.deliver(Intent::StartDownloadScene {
        clear_download_service: false,
    });
    navigator.pump();
    assert_eq!(navigator.stack().len(), 3);
    assert_eq!(window(&host, before), released());

    let before = count(&host);
    navigator.attached();
    assert_eq!(window(&host, before), []);

    assert!(navigator.pop());
    assert_eq!(window(&host, before), applied());
}

#[tokio::test(start_paused = true)]
async fn a_restored_reader_under_another_screen_opens_without_the_window() {
    let host = Host::new();
    settings(&host);
    let answer = host.readers.galleries.expect();
    let mut navigator = start(&host, Some(restored(vec![target(0), Target::History])));
    open(&mut navigator, answer).await;
    navigator.attached();
    assert_eq!(window(&host, 0), []);

    assert!(navigator.pop());
    assert_eq!(window(&host, 0), applied());
}
