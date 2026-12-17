use ehviewer_domain::reader_navigation::{Key, Mode, Side, Zone};
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_reader::page::PageStatus;
use ehviewer_screens::env::Failure;
use ehviewer_screens::reader::{
    Blend, Choice, Dialog, Flag, Move, Notice, PasswordError, Scroll, SettingsPage,
};
use ehviewer_spider::PageError;

use super::convert::{dialog, notice, password_error, state};
use super::records::{
    NavZone, OverlayBlend, PageState, ReaderChoice, ReaderDialog, ReaderFlag, ReaderKey,
    ReaderMode, ReaderMove, ReaderSettingsPage,
};

const BASE: Catalog = Catalog::new(Locale::Base);

#[test]
fn every_mode_zone_and_blend_has_its_record() {
    let modes = [
        (Mode::LeftToRight, ReaderMode::LeftToRight),
        (Mode::RightToLeft, ReaderMode::RightToLeft),
        (Mode::Vertical, ReaderMode::Vertical),
        (Mode::Webtoon, ReaderMode::Webtoon),
        (Mode::ContinuousVertical, ReaderMode::ContinuousVertical),
    ];
    for (mode, record) in modes {
        assert_eq!(ReaderMode::from(mode), record);
    }
    let zones = [
        (Zone::Previous, NavZone::Previous),
        (Zone::Next, NavZone::Next),
        (Zone::Left, NavZone::Left),
        (Zone::Right, NavZone::Right),
    ];
    for (zone, record) in zones {
        assert_eq!(NavZone::from(zone), record);
    }
    let blends = [
        (Blend::Normal, OverlayBlend::Normal),
        (Blend::Multiply, OverlayBlend::Multiply),
        (Blend::Screen, OverlayBlend::Screen),
        (Blend::Overlay, OverlayBlend::Overlay),
        (Blend::Lighten, OverlayBlend::Lighten),
        (Blend::Darken, OverlayBlend::Darken),
    ];
    for (blend, record) in blends {
        assert_eq!(OverlayBlend::from(blend), record);
    }
}

#[test]
fn every_settings_page_converts_both_ways() {
    let pages = [
        (SettingsPage::Mode, ReaderSettingsPage::Mode),
        (SettingsPage::General, ReaderSettingsPage::General),
        (SettingsPage::ColorFilter, ReaderSettingsPage::ColorFilter),
    ];
    for (page, record) in pages {
        assert_eq!(ReaderSettingsPage::from(page), record);
        assert_eq!(SettingsPage::from(record), page);
    }
}

#[test]
fn every_flag_choice_and_key_reaches_the_model() {
    let flags = [
        (ReaderFlag::ShowPageNumber, Flag::ShowPageNumber),
        (ReaderFlag::ShowSeekbar, Flag::ShowSeekbar),
        (ReaderFlag::DoubleTapToZoom, Flag::DoubleTapToZoom),
        (ReaderFlag::Fullscreen, Flag::Fullscreen),
        (ReaderFlag::CutoutShort, Flag::CutoutShort),
        (ReaderFlag::KeepScreenOn, Flag::KeepScreenOn),
        (ReaderFlag::LongTapAction, Flag::LongTapAction),
        (ReaderFlag::PageTransitions, Flag::PageTransitions),
        (ReaderFlag::VolumeKeys, Flag::VolumeKeys),
        (ReaderFlag::VolumeKeysInverted, Flag::VolumeKeysInverted),
        (ReaderFlag::NavigateToPan, Flag::NavigateToPan),
        (ReaderFlag::LandscapeZoom, Flag::LandscapeZoom),
        (ReaderFlag::CropBorders, Flag::CropBorders),
        (ReaderFlag::CustomBrightness, Flag::CustomBrightness),
        (ReaderFlag::ColorFilter, Flag::ColorFilter),
        (ReaderFlag::GrayScale, Flag::GrayScale),
        (ReaderFlag::InvertedColors, Flag::InvertedColors),
    ];
    for (record, flag) in flags {
        assert_eq!(Flag::from(record), flag);
    }
    let choices = [
        (ReaderChoice::ReaderTheme, Choice::ReaderTheme),
        (ReaderChoice::ReadingMode, Choice::ReadingMode),
        (ReaderChoice::Orientation, Choice::Orientation),
        (ReaderChoice::PagerNav, Choice::PagerNav),
        (ReaderChoice::PagerNavInverted, Choice::PagerNavInverted),
        (ReaderChoice::WebtoonNav, Choice::WebtoonNav),
        (ReaderChoice::WebtoonNavInverted, Choice::WebtoonNavInverted),
        (ReaderChoice::WebtoonSidePadding, Choice::WebtoonSidePadding),
        (ReaderChoice::ImageScaleType, Choice::ImageScaleType),
        (ReaderChoice::ZoomStart, Choice::ZoomStart),
        (ReaderChoice::BrightnessValue, Choice::BrightnessValue),
        (ReaderChoice::ColorFilterValue, Choice::ColorFilterValue),
        (ReaderChoice::ColorFilterMode, Choice::ColorFilterMode),
    ];
    for (record, choice) in choices {
        assert_eq!(Choice::from(record), choice);
    }
    let keys = [
        (ReaderKey::Other, Key::Other),
        (ReaderKey::Up, Key::Up),
        (ReaderKey::Down, Key::Down),
        (ReaderKey::VolumeUp, Key::VolumeUp),
        (ReaderKey::VolumeDown, Key::VolumeDown),
    ];
    for (record, key) in keys {
        assert_eq!(Key::from(record), key);
    }
}

#[test]
fn every_move_has_its_record() {
    assert_eq!(ReaderMove::from(Move::To(4)), ReaderMove::To { index: 4 });
    assert_eq!(
        ReaderMove::from(Move::Scroll(Scroll::Down)),
        ReaderMove::Scroll { down: true }
    );
    assert_eq!(
        ReaderMove::from(Move::Scroll(Scroll::Up)),
        ReaderMove::Scroll { down: false }
    );
    assert_eq!(
        ReaderMove::from(Move::Pan(Side::Right)),
        ReaderMove::Pan { right: true }
    );
    assert_eq!(
        ReaderMove::from(Move::Pan(Side::Left)),
        ReaderMove::Pan { right: false }
    );
}

#[test]
fn a_loading_and_a_failed_page_say_what_they_are() {
    assert_eq!(
        state(&PageStatus::Loading { progress: 0.5 }, BASE),
        PageState::Loading { progress: 0.5 }
    );
    assert_eq!(
        state(
            &PageStatus::Failed(Some(PageError::plain("no file".to_owned()))),
            BASE
        ),
        PageState::Failed {
            message: "no file".to_owned()
        }
    );
    let PageState::Failed { message } = state(&PageStatus::Failed(None), BASE) else {
        panic!("a failed page is a failed state");
    };
    assert!(!message.is_empty());
}

#[test]
fn every_notice_and_password_error_has_its_text() {
    let notices = [
        Notice::CannotSave,
        Notice::NoActivity,
        Notice::Copied,
        Notice::PermissionDenied,
        Notice::Saved {
            path: "Pictures/EhViewer/Reader - 1.png".to_owned(),
        },
    ];
    let texts: Vec<_> = notices.iter().map(|shown| notice(shown, BASE)).collect();
    assert!(texts.iter().all(|text| !text.is_empty()));
    assert!(texts[4].contains("Pictures/EhViewer/Reader - 1.png"));
    for (at, text) in texts.iter().enumerate() {
        assert!(texts.iter().skip(at + 1).all(|other| other != text));
    }
    assert_eq!(
        password_error(&PasswordError::Failed(Failure::new("broken")), BASE),
        "broken"
    );
    assert_ne!(
        password_error(&PasswordError::Empty, BASE),
        password_error(&PasswordError::Wrong, BASE)
    );
}

#[test]
fn every_dialog_has_its_record() {
    assert_eq!(
        dialog(
            &Dialog::Password {
                error: Some(PasswordError::Failed(Failure::new("broken"))),
                busy: true,
            },
            BASE
        ),
        ReaderDialog::Password {
            error: Some("broken".to_owned()),
            busy: true,
        }
    );
    assert_eq!(
        dialog(&Dialog::Page { index: 2 }, BASE),
        ReaderDialog::Page { index: 2 }
    );
    assert_eq!(
        dialog(
            &Dialog::Settings {
                page: SettingsPage::ColorFilter
            },
            BASE
        ),
        ReaderDialog::Settings {
            page: ReaderSettingsPage::ColorFilter
        }
    );
}
