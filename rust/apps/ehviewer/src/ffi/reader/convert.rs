//! The reader's view data as the surface's records.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_reader::page::PageStatus;
use ehviewer_screens::reader::{
    Body, Choice, Dialog, Flag, Notice, PasswordError, ReaderModel, ReaderSettings, Reading, View,
};
use ehviewer_spider::PageError;

use super::super::access::narrow;
use super::super::rows::Held;
use super::ReaderSnapshot;
use super::records::{
    NavRegion, OverlayBlend, OverlayColor, PageSize, PageState, ReaderBody, ReaderDialog,
    ReaderPage, ReaderSettingsView, ReadingSnapshot,
};
use super::texts::offered_filter_mode;

/// The text of a failed page: the catalog string of its key in the locale of
/// `catalog`, or the text the site, the transfer or the storage gave.
fn page_error(error: &PageError, catalog: Catalog) -> String {
    error.key().map_or_else(
        || error.text().to_owned(),
        |key| catalog.text(key).to_owned(),
    )
}

pub(super) fn state(status: &PageStatus, catalog: Catalog) -> PageState {
    match status {
        PageStatus::Wait => PageState::Wait,
        PageStatus::Loading { progress } => PageState::Loading {
            progress: *progress,
        },
        PageStatus::Ready(image) => PageState::Ready {
            image: image.id(),
            frame_millis: image
                .durations()
                .iter()
                .map(|duration| u32::try_from(duration.as_millis()).unwrap_or(u32::MAX))
                .collect(),
            plays: image.plays(),
        },
        PageStatus::Failed(error) => PageState::Failed {
            message: error.as_ref().map_or_else(
                || catalog.text(Str::DecodeImageError).to_owned(),
                |error| page_error(error, catalog),
            ),
        },
    }
}

fn reading(
    reading: &Reading,
    model: &ReaderModel,
    catalog: Catalog,
    held: Held,
) -> ReadingSnapshot {
    let loaded = model.pages();
    let (patch, pages) = held.patch(model.row_changes(), loaded.len(), |index| {
        let page = &loaded[index];
        ReaderPage {
            index: narrow(page.index()),
            state: state(&page.status(), catalog),
            size: model.page_size(index).map(|size| PageSize {
                width: size.width,
                height: size.height,
            }),
        }
    });
    ReadingSnapshot {
        title: reading.title.clone(),
        mode: reading.mode.into(),
        pages,
        patch,
        slider: narrow(reading.slider),
        moves: reading.moves,
        reversed: reading.reversed,
        bars: reading.bars,
        overlay: reading.overlay,
        regions: reading
            .regions
            .iter()
            .map(|region| NavRegion {
                zone: region.zone.into(),
                left: region.rect.left,
                top: region.rect.top,
                right: region.rect.right,
                bottom: region.rect.bottom,
            })
            .collect(),
        page_number: reading.page_number,
        seekbar: reading.seekbar,
        dimming: reading.dimming,
        color: reading.color.map(|color| OverlayColor {
            argb: color.argb,
            blend: color.blend.into(),
        }),
    }
}

pub(super) fn password_error(error: &PasswordError, catalog: Catalog) -> String {
    match error {
        PasswordError::Empty => catalog.text(Str::PasswdCannotBeEmpty).to_owned(),
        PasswordError::Wrong => catalog.text(Str::PasswdWrong).to_owned(),
        PasswordError::Failed(failure) => failure.text(catalog),
    }
}

pub(super) fn dialog(dialog: &Dialog, catalog: Catalog) -> ReaderDialog {
    match dialog {
        Dialog::Password { error, busy } => ReaderDialog::Password {
            error: error.as_ref().map(|error| password_error(error, catalog)),
            busy: *busy,
        },
        Dialog::Page { index } => ReaderDialog::Page {
            index: narrow(*index),
        },
        Dialog::Settings { page } => ReaderDialog::Settings {
            page: (*page).into(),
        },
    }
}

pub(super) fn notice(notice: &Notice, catalog: Catalog) -> String {
    match notice {
        Notice::CannotSave => catalog.text(Str::ErrorCantSaveImage).to_owned(),
        Notice::NoActivity => catalog.text(Str::ErrorCantFindActivity).to_owned(),
        Notice::Copied => catalog.text(Str::CopiedToClipboard).to_owned(),
        Notice::PermissionDenied => catalog.text(Str::PermissionDenied).to_owned(),
        Notice::Saved { path } => catalog
            .format(Str::ImageSaved, &[Arg::Text(path)])
            .unwrap_or_default(),
    }
}

fn settings(settings: &ReaderSettings) -> ReaderSettingsView {
    let flag = |flag| settings.flag(flag);
    let choice = |choice| settings.choice(choice);
    ReaderSettingsView {
        show_page_number: flag(Flag::ShowPageNumber),
        show_seekbar: flag(Flag::ShowSeekbar),
        double_tap_to_zoom: flag(Flag::DoubleTapToZoom),
        fullscreen: flag(Flag::Fullscreen),
        cutout_short: flag(Flag::CutoutShort),
        keep_screen_on: flag(Flag::KeepScreenOn),
        long_tap_action: flag(Flag::LongTapAction),
        page_transitions: flag(Flag::PageTransitions),
        volume_keys: flag(Flag::VolumeKeys),
        volume_keys_inverted: flag(Flag::VolumeKeysInverted),
        navigate_to_pan: flag(Flag::NavigateToPan),
        landscape_zoom: flag(Flag::LandscapeZoom),
        crop_borders: flag(Flag::CropBorders),
        custom_brightness: flag(Flag::CustomBrightness),
        color_filter: flag(Flag::ColorFilter),
        gray_scale: flag(Flag::GrayScale),
        inverted_colors: flag(Flag::InvertedColors),
        reader_theme: choice(Choice::ReaderTheme),
        reading_mode: choice(Choice::ReadingMode),
        orientation: choice(Choice::Orientation),
        pager_nav: choice(Choice::PagerNav),
        pager_nav_inverted: choice(Choice::PagerNavInverted),
        webtoon_nav: choice(Choice::WebtoonNav),
        webtoon_nav_inverted: choice(Choice::WebtoonNavInverted),
        webtoon_side_padding: choice(Choice::WebtoonSidePadding),
        image_scale_type: choice(Choice::ImageScaleType),
        zoom_start: choice(Choice::ZoomStart),
        brightness_value: choice(Choice::BrightnessValue),
        color_filter_value: u32::from_ne_bytes(choice(Choice::ColorFilterValue).to_ne_bytes()),
        color_filter_mode: choice(Choice::ColorFilterMode),
    }
}

/// Replaces a stored color filter mode the platform of API level `sdk` does
/// not offer with the default, in the settings and the overlay.
pub(super) fn limit_filter_mode(snapshot: &mut ReaderSnapshot, sdk: u32) {
    let stored = snapshot.settings.color_filter_mode;
    if offered_filter_mode(stored, sdk) == stored {
        return;
    }
    snapshot.settings.color_filter_mode = offered_filter_mode(stored, sdk);
    if let ReaderBody::Reading { reading } = &mut snapshot.body
        && let Some(color) = &mut reading.color
    {
        color.blend = OverlayBlend::Normal;
    }
}

/// The screen as `model` shows it on the platform of API level `sdk`.
pub(super) fn snapshot(
    model: &ReaderModel,
    catalog: Catalog,
    held: Held,
    sdk: u32,
) -> ReaderSnapshot {
    let View {
        body,
        dialog: open,
        notice: message,
        settings: stored,
    } = model.view();
    let mut snapshot = ReaderSnapshot {
        body: match &body {
            Body::Opening => ReaderBody::Opening,
            Body::Failed(failure) => ReaderBody::Failed {
                message: failure.text(catalog),
            },
            Body::Locked => ReaderBody::Locked,
            Body::Reading(shown) => ReaderBody::Reading {
                reading: reading(shown, model, catalog, held),
            },
        },
        dialog: open.as_ref().map(|open| dialog(open, catalog)),
        notice: message.as_ref().map(|message| notice(message, catalog)),
        settings: settings(&stored),
    };
    limit_filter_mode(&mut snapshot, sdk);
    snapshot
}
