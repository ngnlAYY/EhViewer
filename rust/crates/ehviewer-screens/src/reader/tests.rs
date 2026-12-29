use std::sync::Arc;
use std::sync::atomic::Ordering;

use ehviewer_domain::reader_navigation::{DoubleTap, Key, Mode, Side};
use ehviewer_domain::reader_options::Orientation;
use ehviewer_domain::system_bars::BarsEffect;
use ehviewer_effects::request::Request;
use ehviewer_effects::window::Brightness;
use ehviewer_reader::decode::View;
use ehviewer_reader::loader::{PageLoader, ReadProgress};
use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::Size;
use ehviewer_spider::PageError;

use super::{
    Blend, Body, Choice, ColorOverlay, Dialog, Flag, Move, PasswordError, ReaderModel, Reading,
    Scroll, Setting, SettingsPage, Sizes,
};
use crate::env::Failure;
use crate::navigator::{Command, Context, EntryId, Model as _, Saved, Target};
use crate::scope;
use crate::testing::{Host, PASSWORD, Pages, decoded, gallery, loader, locked, opened, settle};
use crate::view::Changes;

pub(super) fn lock_pages<T: Clone>(items: &std::sync::Mutex<Vec<T>>) -> Vec<T> {
    items.lock().unwrap().clone()
}

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

pub(super) fn target(page: i32) -> Target {
    Target::Reader {
        gid: 5,
        token: "token5".to_owned(),
        page,
    }
}

/// A reader of gallery 5 over `count` pages that opened on `start`.
pub(super) async fn reading(
    host: &Arc<Host>,
    count: usize,
    start: usize,
) -> (ReaderModel, PageLoader) {
    let (model, loader, _pages) = reading_pages(host, count, start).await;
    (model, loader)
}

/// [`reading`] with what the pages were asked.
pub(super) async fn reading_pages(
    host: &Arc<Host>,
    count: usize,
    start: usize,
) -> (ReaderModel, PageLoader, Arc<Pages>) {
    let (loader, pages) = loader(count, Some(5), start);
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(host), &target(-1), None);
    assert!(answer.send(opened(loader.clone(), gallery(5))).is_ok());
    settle().await;
    model.pump();
    (model, loader, pages)
}

pub(super) fn body(model: &ReaderModel) -> Reading {
    match model.view().body {
        Body::Reading(reading) => *reading,
        other => panic!("the pages are not open: {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_viewport_told_while_the_pages_open_counts_from_the_first_decode() {
    let host = Host::new();
    let (loader, pages) = loader(5, Some(5), 0);
    pages.stored.lock().unwrap().extend(0..5);
    let answer = host.readers.galleries.expect();
    let saved = Saved::Reader {
        gallery_id: Some(5),
        page: 2,
    };
    let mut model = ReaderModel::new(&context(&host), &target(-1), Some(&saved));
    assert!(model.loader().is_none());
    let viewport = Size {
        width: 1440,
        height: 3200,
    };
    model.set_viewport(viewport);
    assert!(answer.send(opened(loader.clone(), gallery(5))).is_ok());
    settle().await;
    model.pump();
    decoded(&loader, 2).await;

    let view = View {
        viewport: Some(viewport),
        mode: Mode::RightToLeft,
        scale_type: Choice::ImageScaleType.default_value(),
        landscape_zoom: Flag::LandscapeZoom.default_value(),
    };
    assert!(!pages.sought_without_view.load(Ordering::SeqCst));
    assert_eq!(lock_pages(&pages.views).first(), Some(&view));
    assert_eq!(model.loader().map(|loader| loader.size()), Some(5));
}

#[tokio::test(start_paused = true)]
async fn the_decoder_hears_each_change_of_the_view_and_pages_keep_their_images() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    pages.store(&loader, 0);
    decoded(&loader, 0).await;
    let image = match loader.pages()[0].status() {
        PageStatus::Ready(image) => image.id(),
        other => panic!("not ready: {other:?}"),
    };
    let told = || *pages.views.lock().unwrap().last().unwrap();
    assert_eq!(told().viewport, None);

    let viewport = Size {
        width: 1080,
        height: 2400,
    };
    model.set_viewport(viewport);
    assert_eq!(told().viewport, Some(viewport));
    model.set(Setting::Choice(Choice::ReadingMode, 4));
    assert_eq!(told().mode, Mode::Webtoon);
    model.set(Setting::Choice(Choice::ImageScaleType, 5));
    assert_eq!(told().scale_type, 5);
    let zoom = !Flag::LandscapeZoom.default_value();
    model.set(Setting::Flag(Flag::LandscapeZoom, zoom));
    assert_eq!(told().landscape_zoom, zoom);
    assert_eq!(told().viewport, Some(viewport));
    assert!(matches!(
        loader.pages()[0].status(),
        PageStatus::Ready(kept) if kept.id() == image
    ));
}

#[tokio::test(start_paused = true)]
async fn the_pages_open_at_the_start_page() {
    let host = Host::new();
    let (loader, pages) = loader(5, Some(5), 2);
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(2), None);
    assert!(matches!(model.view().body, Body::Opening));
    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    model.pump();

    assert_eq!(
        lock_pages(&host.readers.opened),
        [(5, "token5".to_owned(), 2)]
    );
    let reading = body(&model);
    assert_eq!(reading.title, "Title");
    assert_eq!(reading.slider, 3);
    assert_eq!(model.pages().len(), 5);
    assert_eq!(reading.mode, Mode::RightToLeft);
    assert!(reading.reversed);
    assert!(!reading.bars);
    assert!(
        pages
            .fetched
            .lock()
            .unwrap()
            .iter()
            .any(|(index, ..)| *index == 2)
    );
    assert_eq!(
        model.saved(),
        Saved::Reader {
            gallery_id: Some(5),
            page: 2
        }
    );
}

#[tokio::test(start_paused = true)]
async fn the_gallery_decides_the_reading_mode_until_a_mode_is_set() {
    let host = Host::new();
    let (loader, _pages) = loader(3, Some(5), 0);
    let mut webtoon = gallery(5);
    webtoon.tags = vec!["other:webtoon".to_owned()];
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    assert!(answer.send(opened(loader, webtoon)).is_ok());
    settle().await;
    model.pump();
    assert_eq!(body(&model).mode, Mode::Webtoon);

    model.set(Setting::Choice(Choice::ReadingMode, 1));
    assert_eq!(body(&model).mode, Mode::LeftToRight);
    assert!(!body(&model).reversed);
    assert_eq!(
        lock_pages(&host.readers.stored).last(),
        Some(&Setting::Choice(Choice::ReadingMode, 1))
    );
}

#[tokio::test(start_paused = true)]
async fn a_failure_to_open_is_the_body() {
    let host = Host::new();
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    assert!(answer.send(Err(Failure::new("no pages"))).is_ok());
    settle().await;
    model.pump();
    assert!(matches!(model.view().body, Body::Failed(failure) if failure.message() == "no pages"));
    model.slider_to(2);
    model.page_shown(1);
    assert_eq!(model.take_moves(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_new_user_sees_the_navigation_overlay_once() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    assert!(body(&model).overlay);
    assert_eq!(
        lock_pages(&host.readers.stored),
        [Setting::Flag(Flag::NavigationOverlayNewUser, false)]
    );
    model.touch_released();
    assert!(!body(&model).overlay);

    let (model, _loader) = reading(&host, 3, 0).await;
    assert!(!body(&model).overlay);

    host.readers
        .settings
        .lock()
        .unwrap()
        .apply(Setting::Flag(Flag::NavigationOverlayOnStart, true));
    let (model, _loader) = reading(&host, 3, 0).await;
    assert!(body(&model).overlay);
    drop(model);
}

#[tokio::test(start_paused = true)]
async fn page_states_reach_the_view_and_wake_the_renderer() {
    let host = Host::new();
    let (loader, pages) = loader(4, None, 0);
    let answer = host.readers.galleries.expect();
    let context = context(&host);
    let changes = context.changes.clone();
    let mut model = ReaderModel::new(&context, &target(0), None);
    assert!(answer.send(opened(loader.clone(), gallery(5))).is_ok());
    settle().await;
    model.pump();
    assert!(matches!(model.pages()[0].status(), PageStatus::Wait));

    let before = changes.revision();
    let wakes = scope::wakes();
    loader.notify_percent(0, 0.5);
    settle().await;
    assert!(wakes.has_changed().unwrap());
    model.pump();
    assert!(changes.revision() > before);
    assert!(matches!(
        model.pages()[0].status(),
        PageStatus::Loading { progress } if (progress - 0.5).abs() < f32::EPSILON
    ));

    pages.store(&loader, 0);
    decoded(&loader, 0).await;
    assert!(matches!(model.pages()[0].status(), PageStatus::Ready(_)));

    loader.notify_failed(1, Some(PageError::plain("gone".to_owned())));
    assert!(matches!(
        &model.pages()[1].status(),
        PageStatus::Failed(Some(error)) if error.text() == "gone"
    ));
    model.retry(1, true);
    assert!(pages.fetched.lock().unwrap().contains(&(1, true, true)));
    model.retry(9, false);
}

#[tokio::test(start_paused = true)]
async fn the_slider_and_the_viewer_follow_each_other_until_the_touch_ends() {
    let host = Host::new();
    let (mut model, loader) = reading(&host, 10, 0).await;
    model.toggle_bars();
    assert!(body(&model).bars);

    model.page_shown(3);
    let reading = body(&model);
    assert_eq!(reading.slider, 4);
    assert!(!reading.bars);
    assert_eq!(loader.start_page(), 3);

    model.slider_to(9);
    assert_eq!(body(&model).slider, 9);
    assert_eq!(loader.start_page(), 8);
    assert_eq!(model.take_moves(), [Move::To(8)]);
    assert_eq!(model.take_moves(), [] as [_; 0]);
    model.page_shown(5);
    assert_eq!(body(&model).slider, 9);
    model.slider_to(99);
    assert_eq!(body(&model).slider, 10);

    model.touch_released();
    model.page_shown(6);
    assert_eq!(body(&model).slider, 7);
    model.page_shown(40);
    assert_eq!(body(&model).slider, 7);
}

#[test]
fn a_page_never_decoded_takes_the_size_of_the_nearest_decoded_page_the_earlier_of_two() {
    let size = |width| Some(Size { width, height: 10 });
    let stand_ins = |sizes: &Sizes| (0..7).map(|index| sizes.get(index)).collect::<Vec<_>>();
    let nearest = [
        size(1),
        size(1),
        size(1),
        size(1),
        size(2),
        size(2),
        size(2),
    ];
    assert_eq!(Sizes::of(Vec::new()).get(0), None);
    assert_eq!(Sizes::of(vec![None, None]).get(1), None);
    let decoded = vec![None, size(1), None, None, None, size(2), None];
    assert_eq!(stand_ins(&Sizes::of(decoded)), nearest);

    // Sizes that come one by one end the same, and tell the pages they change.
    let mut sizes = Sizes::of(vec![None; 7]);
    let mut changed = Vec::new();
    sizes.update(5, size(2), |index| changed.push(index));
    assert_eq!(changed, [0, 1, 2, 3, 4, 5, 6]);
    changed.clear();
    sizes.update(1, size(1), |index| changed.push(index));
    assert_eq!(changed, [0, 1, 2, 3]);
    assert_eq!(stand_ins(&sizes), nearest);
    changed.clear();
    sizes.update(1, size(1), |index| changed.push(index));
    sizes.update(1, None, |index| changed.push(index));
    assert_eq!(changed, [] as [usize; 0]);
}

#[tokio::test(start_paused = true)]
async fn every_move_asked_of_the_viewer_changes_the_view() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 10, 4).await;
    assert_eq!(body(&model).moves, 0);
    // The same tap twice asks for the same page and leaves the rest of the
    // view as it is: the count tells the viewer to take each move.
    model.tap(0.1, 0.5, None);
    assert_eq!(body(&model).moves, 1);
    assert_eq!(model.take_moves(), [Move::To(5)]);
    assert_eq!(body(&model).moves, 1, "taking the moves asks for none");
    model.tap(0.1, 0.5, None);
    model.tap(0.1, 0.5, Some(3.0));
    model.slider_to(2);
    assert_eq!(body(&model).moves, 4);
    // A tap that opens the bars asks for no move.
    model.tap(0.5, 0.5, None);
    assert_eq!(body(&model).moves, 4);
}

#[tokio::test(start_paused = true)]
async fn taps_turn_pages_pan_or_open_the_bars() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 10, 4).await;
    // Right to left: the left zone goes forward.
    model.tap(0.1, 0.5, None);
    assert_eq!(model.take_moves(), [Move::To(5)]);
    model.tap(0.9, 0.5, None);
    assert_eq!(model.take_moves(), [Move::To(3)]);
    model.tap(0.1, 0.5, Some(3.0));
    assert_eq!(model.take_moves(), [Move::Pan(Side::Left)]);
    model.tap(0.1, 0.5, Some(0.5));
    assert_eq!(model.take_moves(), [Move::To(5)]);
    model.set(Setting::Flag(Flag::NavigateToPan, false));
    model.tap(0.1, 0.5, Some(3.0));
    assert_eq!(model.take_moves(), [Move::To(5)]);

    model.tap(0.5, 0.5, None);
    assert!(body(&model).bars);
    model.tap(0.5, 0.5, None);
    assert!(!body(&model).bars);

    model.set(Setting::Choice(Choice::PagerNav, 5));
    assert_eq!(body(&model).regions, [] as [_; 0]);
    assert!(body(&model).overlay);
    model.tap(0.1, 0.5, None);
    assert!(body(&model).bars);
}

#[tokio::test(start_paused = true)]
async fn the_overlay_shows_when_the_tap_layout_or_its_inversion_changes() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 2, 1).await;
    model.touch_released();
    model.set(Setting::Choice(Choice::PagerNavInverted, 1));
    assert!(body(&model).overlay);
    model.touch_released();
    model.set(Setting::Choice(Choice::PagerNavInverted, 1));
    model.set(Setting::Choice(Choice::WebtoonNav, 5));
    assert!(!body(&model).overlay);
    model.set(Setting::Choice(Choice::ReadingMode, 4));
    assert!(body(&model).overlay);
}

#[tokio::test(start_paused = true)]
async fn taps_stop_at_the_ends_and_a_webtoon_scrolls() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 2, 1).await;
    model.tap(0.1, 0.5, None);
    assert_eq!(model.take_moves(), [] as [_; 0]);

    model.set(Setting::Choice(Choice::ReadingMode, 4));
    model.set(Setting::Choice(Choice::WebtoonNavInverted, 2));
    assert_eq!(body(&model).regions.len(), 4);
    model.tap(0.5, 0.1, None);
    assert_eq!(model.take_moves(), [Move::Scroll(Scroll::Down)]);
    model.tap(0.5, 0.9, None);
    assert_eq!(model.take_moves(), [Move::Scroll(Scroll::Up)]);
}

#[tokio::test(start_paused = true)]
async fn keys_turn_pages_and_the_volume_keys_need_their_setting() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 10, 4).await;
    assert!(model.key(Key::Down, true));
    assert_eq!(model.take_moves(), [Move::To(5)]);
    assert!(model.key(Key::Up, true));
    assert_eq!(model.take_moves(), [Move::To(3)]);
    assert!(!model.key(Key::Up, false));
    assert!(!model.key(Key::VolumeDown, true));

    model.set(Setting::Flag(Flag::VolumeKeys, true));
    assert!(model.key(Key::VolumeDown, true));
    assert_eq!(model.take_moves(), [Move::To(5)]);
    model.set(Setting::Flag(Flag::VolumeKeysInverted, true));
    assert!(model.key(Key::VolumeDown, true));
    assert_eq!(model.take_moves(), [Move::To(3)]);
    model.toggle_bars();
    assert!(!model.key(Key::VolumeDown, true));
    assert!(model.key(Key::Down, true));

    model.set(Setting::Choice(Choice::ReadingMode, 5));
    model.take_moves();
    assert!(model.key(Key::Up, true));
    assert_eq!(model.take_moves(), [Move::Scroll(Scroll::Up)]);
}

#[tokio::test(start_paused = true)]
async fn the_wheel_turns_the_pager_and_leaves_a_continuous_reader() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 10, 4).await;
    model.wheel(true);
    assert_eq!(model.take_moves(), [Move::To(5)]);
    model.wheel(false);
    assert_eq!(model.take_moves(), [Move::To(3)]);
    model.set(Setting::Choice(Choice::ReadingMode, 5));
    model.take_moves();
    model.wheel(true);
    assert_eq!(model.take_moves(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_double_tap_follows_its_setting() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 2, 0).await;
    assert_eq!(model.double_tap(Some(0.0)), DoubleTap::ZoomIn);
    assert_eq!(model.double_tap(Some(1.0)), DoubleTap::ResetZoom);
    assert_eq!(model.double_tap(None), DoubleTap::Ignore);
    model.set(Setting::Flag(Flag::DoubleTapToZoom, false));
    assert_eq!(model.double_tap(Some(0.0)), DoubleTap::Ignore);
}

#[tokio::test(start_paused = true)]
async fn settings_apply_their_effects_and_the_overlays_are_view_data() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    let requests = host.effects.requests();
    assert!(requests.contains(&Request::HoldOrientation(Orientation::Default)));
    assert!(requests.contains(&Request::KeepScreenOn(true)));
    assert!(requests.contains(&Request::SetBrightness(Brightness::System)));
    assert!(requests.contains(&Request::Bars(BarsEffect::HideStatusBar)));

    model.set(Setting::Choice(Choice::Orientation, 4));
    model.set(Setting::Flag(Flag::KeepScreenOn, false));
    model.set(Setting::Flag(Flag::CustomBrightness, true));
    model.set(Setting::Choice(Choice::BrightnessValue, -300));
    model.set(Setting::Flag(Flag::Fullscreen, false));
    let requests = host.effects.requests();
    assert!(requests.contains(&Request::HoldOrientation(Orientation::LockedPortrait)));
    assert!(requests.contains(&Request::KeepScreenOn(false)));
    assert!(requests.contains(&Request::SetBrightness(Brightness::Minimum)));
    assert_eq!(
        requests.last(),
        Some(&Request::Bars(BarsEffect::ShowNavigationBar))
    );
    assert_eq!(body(&model).dimming, Some(-75));
    assert_eq!(model.view().settings.choice(Choice::BrightnessValue), -75);

    assert_eq!(body(&model).color, None);
    model.set(Setting::Flag(Flag::ColorFilter, true));
    model.set(Setting::Choice(Choice::ColorFilterValue, -1));
    model.set(Setting::Choice(Choice::ColorFilterMode, 3));
    assert_eq!(
        body(&model).color,
        Some(ColorOverlay {
            argb: u32::MAX,
            blend: Blend::Overlay
        })
    );
    model.set(Setting::Choice(Choice::ColorFilterMode, 9));
    assert_eq!(body(&model).color.unwrap().blend, Blend::Darken);
    assert_eq!(Blend::from_setting(0), Blend::Normal);
    assert_eq!(Blend::from_setting(1), Blend::Multiply);
    assert_eq!(Blend::from_setting(2), Blend::Screen);
    assert_eq!(Blend::from_setting(4), Blend::Lighten);

    model.page_shown(2);
    model.set(Setting::Flag(Flag::CropBorders, true));
    assert_eq!(*pages.cropped.lock().unwrap(), [true]);
    assert!(matches!(
        loader.pages()[2].status(),
        PageStatus::Wait | PageStatus::Loading { .. }
    ));
    model.set(Setting::Flag(Flag::ShowPageNumber, true));
    assert!(body(&model).page_number);
    model.toggle_bars();
    assert!(!body(&model).page_number);
    assert!(body(&model).seekbar);
}

#[tokio::test(start_paused = true)]
async fn an_attached_activity_gets_the_window_of_the_open_reader_again() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.set(Setting::Choice(Choice::Orientation, 4));
    model.set(Setting::Flag(Flag::CustomBrightness, true));
    model.set(Setting::Choice(Choice::BrightnessValue, -300));
    let before = host.effects.requests().len();
    model.on_attached();
    let requests = host.effects.requests().split_off(before);
    for request in [
        Request::HoldOrientation(Orientation::LockedPortrait),
        Request::KeepScreenOn(true),
        Request::SetBrightness(Brightness::Minimum),
        Request::Bars(BarsEffect::HideStatusBar),
        Request::Bars(BarsEffect::HideNavigationBar),
    ] {
        assert!(requests.contains(&request), "{request:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_settings_sheet_hides_the_bars_on_the_color_filter_page() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.settings_page(SettingsPage::General);
    assert_eq!(model.view().dialog, None);
    model.open_settings();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Settings {
            page: SettingsPage::Mode
        })
    );
    model.settings_page(SettingsPage::ColorFilter);
    assert!(!body(&model).bars);
    model.settings_page(SettingsPage::General);
    assert!(body(&model).bars);
    model.dismiss_dialog();
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn leaving_closes_the_loader_stores_the_progress_and_gives_the_window_back() {
    let host = Host::new();
    let (loader, pages) = loader(6, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    model.pump();
    model.page_shown(4);
    drop(model);

    assert!(pages.closed.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(
        lock_pages(&host.readers.progress),
        [ReadProgress {
            gallery_id: 5,
            page: 4
        }]
    );
    let requests = host.effects.requests();
    assert!(requests.contains(&Request::ReleaseOrientation));
    assert!(requests.contains(&Request::KeepScreenOn(false)));
    assert_eq!(
        requests.last(),
        Some(&Request::Bars(BarsEffect::SetBehavior(
            ehviewer_domain::system_bars::BarsBehavior::Default
        )))
    );
}

#[tokio::test(start_paused = true)]
async fn leaving_before_the_pages_arrive_still_closes_them() {
    let host = Host::new();
    let (loader, pages) = loader(2, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    model.close();
    model.close();
    assert!(pages.closed.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(lock_pages(&host.readers.progress), [] as [_; 0]);
    drop(model);

    let waiting = host.readers.galleries.expect();
    let model = ReaderModel::new(&context(&host), &target(0), None);
    drop(model);
    drop(waiting);
    assert_eq!(lock_pages(&host.readers.progress), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_restart_reopens_on_the_saved_page_of_the_same_gallery() {
    let host = Host::new();
    let (loader, _pages) = loader(8, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let saved = Saved::Reader {
        gallery_id: Some(5),
        page: 6,
    };
    let mut model = ReaderModel::new(&context(&host), &target(1), Some(&saved));
    assert_eq!(
        lock_pages(&host.readers.opened),
        [(5, "token5".to_owned(), 6)]
    );
    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    model.pump();
    assert_eq!(body(&model).slider, 7);
    assert_eq!(model.saved(), saved);

    let other = Saved::Reader {
        gallery_id: Some(9),
        page: 6,
    };
    let _answer = host.readers.galleries.expect();
    let model = ReaderModel::new(&context(&host), &target(1), Some(&other));
    assert_eq!(model.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn a_reader_that_never_showed_a_page_saves_none() {
    let host = Host::new();
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(-1), None);
    assert_eq!(model.saved(), Saved::Blank);
    assert!(answer.send(Err(Failure::new("offline"))).is_ok());
    settle().await;
    model.pump();
    assert_eq!(model.saved(), Saved::Blank);
    // Restored from that, the reader opens at the destination's page.
    let _answer = host.readers.galleries.expect();
    let _restored = ReaderModel::new(&context(&host), &target(-1), Some(&model.saved()));
    assert_eq!(
        lock_pages(&host.readers.opened).last(),
        Some(&(5, "token5".to_owned(), -1))
    );
}

#[tokio::test(start_paused = true)]
async fn an_archive_asks_for_its_password_until_it_is_right() {
    let host = Host::new();
    let (loader, pages) = loader(3, None, 0);
    let answer = host.readers.archives.expect();
    let mut model = ReaderModel::new(
        &context(&host),
        &Target::ReaderArchive {
            source: "/books/a.cbz".to_owned(),
        },
        None,
    );
    assert_eq!(lock_pages(&host.readers.archived), ["/books/a.cbz"]);
    assert!(answer.send(Ok(locked(loader))).is_ok());
    settle().await;
    model.pump();
    assert!(matches!(model.view().body, Body::Locked));
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Password {
            error: None,
            busy: false
        })
    );
    assert_eq!(model.saved(), Saved::Blank);

    model.password_entered("  ");
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Password {
            error: Some(PasswordError::Empty),
            busy: false
        })
    );
    model.password_entered("wrong");
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Password {
            error: None,
            busy: true
        })
    );
    model.password_entered("ignored while busy");
    settle().await;
    model.pump();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Password {
            error: Some(PasswordError::Wrong),
            busy: false
        })
    );
    model.password_entered("nul\0");
    settle().await;
    model.pump();
    assert!(matches!(
        model.view().dialog,
        Some(Dialog::Password {
            error: Some(PasswordError::Failed(_)),
            ..
        })
    ));

    model.password_entered(PASSWORD);
    settle().await;
    model.pump();
    settle().await;
    model.pump();
    assert_eq!(model.view().dialog, None);
    assert_eq!(model.pages().len(), 3);
    model.password_entered("later");
    drop(model);
    assert!(pages.closed.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(lock_pages(&host.readers.progress), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn leaving_while_the_unlocked_archive_waits_to_show_closes_it() {
    let host = Host::new();
    let (loader, pages) = loader(3, None, 0);
    let answer = host.readers.archives.expect();
    let mut model = ReaderModel::new(
        &context(&host),
        &Target::ReaderArchive {
            source: "locked.cbz".to_owned(),
        },
        None,
    );
    assert!(answer.send(Ok(locked(loader))).is_ok());
    settle().await;
    model.pump();
    model.password_entered(PASSWORD);
    settle().await;
    model.pump();
    settle().await;
    // The opened archive is in the scope's channel, not shown yet.
    model.close();
    assert!(pages.closed.load(std::sync::atomic::Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
async fn dismissing_the_password_dialog_leaves_the_screen() {
    let host = Host::new();
    let (loader, _pages) = loader(3, None, 0);
    let answer = host.readers.archives.expect();
    let mut model = ReaderModel::new(
        &context(&host),
        &Target::ReaderArchive {
            source: "a.cbz".to_owned(),
        },
        None,
    );
    model.password_dismissed();
    assert_eq!(model.pump(), [Command::Pop]);
    assert!(answer.send(Ok(locked(loader))).is_ok());
}

#[tokio::test(start_paused = true)]
async fn an_archive_opens_without_a_password_or_fails() {
    let host = Host::new();
    let (loader, _pages) = loader(2, None, 0);
    let answer = host.readers.archives.expect();
    let archive = Target::ReaderArchive {
        source: "a.cbz".to_owned(),
    };
    let mut model = ReaderModel::new(&context(&host), &archive, None);
    assert!(answer.send(Ok(crate::env::Archive::Ready(loader))).is_ok());
    settle().await;
    model.pump();
    assert_eq!(body(&model).slider, 1);
    assert_eq!(model.double_tap(None), DoubleTap::Ignore);
    drop(model);

    let answer = host.readers.archives.expect();
    let mut model = ReaderModel::new(&context(&host), &archive, None);
    assert!(answer.send(Err(Failure::new("not an archive"))).is_ok());
    settle().await;
    model.pump();
    assert!(matches!(model.view().body, Body::Failed(_)));
}

#[test]
fn the_settings_default_to_the_catalog() {
    let defaults = super::ReaderSettings::read(Flag::default_value, Choice::default_value);
    assert!(defaults.flag(Flag::ShowSeekbar));
    assert!(!defaults.flag(Flag::VolumeKeys));
    assert_eq!(defaults.choice(Choice::ReaderTheme), 1);
    assert_eq!(Flag::ALL.len(), 19);
    assert_eq!(Choice::ALL.len(), 13);
}

#[tokio::test(start_paused = true)]
async fn inputs_before_the_pages_open_do_nothing() {
    let host = Host::new();
    let _answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    model.page_shown(0);
    model.slider_to(3);
    model.touch_released();
    model.toggle_bars();
    model.tap(0.1, 0.5, None);
    assert!(!model.key(Key::Down, true));
    model.retry(0, false);
    model.open_settings();
    model.page_pressed(0);
    model.password_entered("text");
    model.settings_page(SettingsPage::General);
    assert_eq!(model.take_moves(), [] as [_; 0]);
    assert_eq!(model.view().dialog, None);
    assert_eq!(host.effects.requests(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn settings_changed_before_the_pages_open_are_stored_and_used_by_them() {
    let host = Host::new();
    let (loader, pages) = loader(3, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let mut model = ReaderModel::new(&context(&host), &target(0), None);
    let changes = [
        Setting::Flag(Flag::CropBorders, true),
        Setting::Choice(Choice::ReadingMode, 4),
    ];
    for change in changes {
        model.set(change);
    }
    assert_eq!(lock_pages(&host.readers.stored), changes);
    assert_eq!(lock_pages(&pages.cropped), [] as [bool; 0]);
    assert!(matches!(model.view().body, Body::Opening));

    assert!(answer.send(opened(loader, gallery(5))).is_ok());
    settle().await;
    model.pump();
    assert_eq!(body(&model).mode, Mode::Webtoon);
}

#[tokio::test(start_paused = true)]
async fn a_tap_names_the_side_it_pans_toward() {
    let host = Host::new();
    let (model, _loader) = reading(&host, 10, 4).await;
    assert_eq!(model.pan_side(0.1, 0.5), Some(Side::Left));
    assert_eq!(model.pan_side(0.9, 0.5), Some(Side::Right));
    assert_eq!(model.pan_side(0.5, 0.5), None);
}
