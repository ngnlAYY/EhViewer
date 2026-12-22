//! The reader's texts in the shell's locale.

use super::super::access::text;
use ehviewer_i18n::{Catalog, Str};

/// A value of a choice with its label.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ChoiceLabel {
    /// The stored value.
    pub value: i32,
    /// The text of the choice.
    pub label: String,
}

/// The choices of every list the settings and the bars offer.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ReaderOptions {
    /// The reading modes.
    pub reading_mode: Vec<ChoiceLabel>,
    /// The orientations.
    pub orientation: Vec<ChoiceLabel>,
    /// The tap layouts of a pager.
    pub pager_nav: Vec<ChoiceLabel>,
    /// The tap layouts of a webtoon.
    pub webtoon_nav: Vec<ChoiceLabel>,
    /// Which tap zones swap sides.
    pub tapping_inverted: Vec<ChoiceLabel>,
    /// How a page is scaled.
    pub scale_type: Vec<ChoiceLabel>,
    /// Where a zoomed page starts.
    pub zoom_start: Vec<ChoiceLabel>,
    /// The side paddings of a webtoon.
    pub side_padding: Vec<ChoiceLabel>,
    /// The page backgrounds.
    pub reader_theme: Vec<ChoiceLabel>,
    /// How the color overlay blends.
    pub color_filter_mode: Vec<ChoiceLabel>,
}

/// The texts of the reader screen.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ReaderTexts {
    /// The title of the password dialog.
    pub password_title: String,
    /// The hint of the password field.
    pub password_hint: String,
    /// The retry button of a failed page.
    pub retry: String,
    /// The name of the previous-page zone.
    pub zone_previous: String,
    /// The name of the next-page zone.
    pub zone_next: String,
    /// The name of the left zone.
    pub zone_left: String,
    /// The name of the right zone.
    pub zone_right: String,
    /// The page sheet's refresh action.
    pub action_refresh: String,
    /// The page sheet's view-original action.
    pub action_view_original: String,
    /// The page sheet's share action.
    pub action_share: String,
    /// The page sheet's copy action.
    pub action_copy: String,
    /// The page sheet's save action.
    pub action_save: String,
    /// The page sheet's save-to action.
    pub action_save_to: String,
    /// The bar button of the reading mode.
    pub bar_viewer: String,
    /// The bar button of the orientation.
    pub bar_rotation: String,
    /// The bar button of the border cropping.
    pub bar_crop_borders: String,
    /// The bar button of the settings.
    pub bar_settings: String,
    /// The tab of the reading mode settings.
    pub tab_mode: String,
    /// The tab of the general settings.
    pub tab_general: String,
    /// The tab of the color filter settings.
    pub tab_color_filter: String,
    /// The heading of the pager viewer's settings.
    pub pager_viewer: String,
    /// The heading of the webtoon viewer's settings.
    pub webtoon_viewer: String,
    /// The label of the reading mode setting.
    pub setting_reading_mode: String,
    /// The label of the orientation setting.
    pub setting_orientation: String,
    /// The label of the navigation layout setting.
    pub setting_navigation: String,
    /// The label of the inverted tapping setting.
    pub setting_tapping_inverted: String,
    /// The label of the pan-by-tapping setting.
    pub setting_navigate_pan: String,
    /// The label of the scale type setting.
    pub setting_scale_type: String,
    /// The label of the landscape zoom setting.
    pub setting_landscape_zoom: String,
    /// The label of the zoom start setting.
    pub setting_zoom_start: String,
    /// The label of the border cropping setting.
    pub setting_crop_borders: String,
    /// The label of the webtoon side padding setting.
    pub setting_side_padding: String,
    /// The label of the reader theme setting.
    pub setting_reader_theme: String,
    /// The label of the page number setting.
    pub setting_page_number: String,
    /// The label of the seekbar setting.
    pub setting_seekbar: String,
    /// The label of the double tap setting.
    pub setting_double_tap: String,
    /// The label of the fullscreen setting.
    pub setting_fullscreen: String,
    /// The label of the cutout setting.
    pub setting_cutout: String,
    /// The label of the keep screen on setting.
    pub setting_keep_screen_on: String,
    /// The label of the long tap setting.
    pub setting_long_tap: String,
    /// The label of the page transitions setting.
    pub setting_page_transitions: String,
    /// The label of the volume keys setting.
    pub setting_volume_keys: String,
    /// The label of the inverted volume keys setting.
    pub setting_volume_keys_inverted: String,
    /// The label of the custom brightness setting.
    pub setting_custom_brightness: String,
    /// The label of the color filter setting.
    pub setting_color_filter: String,
    /// The label of the color filter mode setting.
    pub setting_color_filter_mode: String,
    /// The label of the gray scale setting.
    pub setting_gray_scale: String,
    /// The label of the inverted colors setting.
    pub setting_inverted_colors: String,
    /// The lists of choices.
    pub options: ReaderOptions,
}

fn choices(catalog: Catalog, entries: &[(i32, Str)]) -> Vec<ChoiceLabel> {
    entries
        .iter()
        .map(|&(value, key)| ChoiceLabel {
            value,
            label: text(catalog, key),
        })
        .collect()
}

fn navigations(catalog: Catalog) -> Vec<ChoiceLabel> {
    choices(
        catalog,
        &[
            (0, Str::LabelDefault),
            (1, Str::LNav),
            (2, Str::KindlishNav),
            (3, Str::EdgeNav),
            (4, Str::RightAndLeftNav),
            (5, Str::DisabledNav),
        ],
    )
}

/// The first API level whose hardware canvas has the blend modes beyond
/// multiply and screen.
const SDK_BLEND_MODES: u32 = 28;
/// The first stored value of a color filter mode that needs them.
const FIRST_EXTENDED_MODE: i32 = 3;

/// The stored color filter mode `value` as the platform of API level `sdk`
/// offers it: one it does not offer is the default. Level 0 is a platform
/// other than Android, which offers every mode.
pub(super) const fn offered_filter_mode(value: i32, sdk: u32) -> i32 {
    if value >= FIRST_EXTENDED_MODE && sdk != 0 && sdk < SDK_BLEND_MODES {
        0
    } else {
        value
    }
}

fn options(catalog: Catalog, sdk: u32) -> ReaderOptions {
    ReaderOptions {
        reading_mode: choices(
            catalog,
            &[
                (0, Str::LabelDefault),
                (1, Str::LeftToRightViewer),
                (2, Str::RightToLeftViewer),
                (3, Str::VerticalViewer),
                (4, Str::WebtoonViewer),
                (5, Str::VerticalPlusViewer),
            ],
        ),
        orientation: choices(
            catalog,
            &[
                (0, Str::LabelDefault),
                (1, Str::RotationFree),
                (2, Str::RotationPortrait),
                (3, Str::RotationLandscape),
                (4, Str::RotationForcePortrait),
                (5, Str::RotationForceLandscape),
                (6, Str::RotationReversePortrait),
            ],
        ),
        pager_nav: navigations(catalog),
        webtoon_nav: navigations(catalog),
        tapping_inverted: choices(
            catalog,
            &[
                (0, Str::TappingInvertedNone),
                (1, Str::TappingInvertedHorizontal),
                (2, Str::TappingInvertedVertical),
                (3, Str::TappingInvertedBoth),
            ],
        ),
        scale_type: choices(
            catalog,
            &[
                (1, Str::ScaleTypeFitScreen),
                (2, Str::ScaleTypeStretch),
                (3, Str::ScaleTypeFitWidth),
                (4, Str::ScaleTypeFitHeight),
                (5, Str::ScaleTypeOriginalSize),
                (6, Str::ScaleTypeSmartFit),
            ],
        ),
        zoom_start: choices(
            catalog,
            &[
                (1, Str::ZoomStartAutomatic),
                (2, Str::ZoomStartLeft),
                (3, Str::ZoomStartRight),
                (4, Str::ZoomStartCenter),
            ],
        ),
        side_padding: choices(
            catalog,
            &[
                (0, Str::WebtoonSidePadding0),
                (5, Str::WebtoonSidePadding5),
                (10, Str::WebtoonSidePadding10),
                (15, Str::WebtoonSidePadding15),
                (20, Str::WebtoonSidePadding20),
                (25, Str::WebtoonSidePadding25),
            ],
        ),
        reader_theme: choices(
            catalog,
            &[
                (1, Str::BlackBackground),
                (2, Str::GrayBackground),
                (0, Str::WhiteBackground),
                (3, Str::AutomaticBackground),
            ],
        ),
        color_filter_mode: choices(
            catalog,
            &[
                (0, Str::LabelDefault),
                (1, Str::FilterModeMultiply),
                (2, Str::FilterModeScreen),
                (3, Str::FilterModeOverlay),
                (4, Str::FilterModeLighten),
                (5, Str::FilterModeDarken),
            ],
        )
        .into_iter()
        .filter(|choice| offered_filter_mode(choice.value, sdk) == choice.value)
        .collect(),
    }
}

/// The texts of the reader screen in the locale of `catalog` on the platform
/// of API level `sdk`.
pub(super) fn texts(catalog: Catalog, sdk: u32) -> ReaderTexts {
    let t = |key| text(catalog, key);
    ReaderTexts {
        password_title: t(Str::ArchiveNeedPasswd),
        password_hint: t(Str::ArchivePasswd),
        retry: t(Str::ActionRetry),
        zone_previous: t(Str::NavZonePrev),
        zone_next: t(Str::NavZoneNext),
        zone_left: t(Str::NavZoneLeft),
        zone_right: t(Str::NavZoneRight),
        action_refresh: t(Str::Refresh),
        action_view_original: t(Str::ViewOriginal),
        action_share: t(Str::ActionShare),
        action_copy: t(Str::ActionCopy),
        action_save: t(Str::ActionSave),
        action_save_to: t(Str::ActionSaveTo),
        bar_viewer: t(Str::Viewer),
        bar_rotation: t(Str::PrefRotationType),
        bar_crop_borders: t(Str::PrefCropBorders),
        bar_settings: t(Str::ActionSettings),
        tab_mode: t(Str::PrefCategoryReadingMode),
        tab_general: t(Str::PrefCategoryGeneral),
        tab_color_filter: t(Str::CustomFilter),
        pager_viewer: t(Str::PagerViewer),
        webtoon_viewer: t(Str::WebtoonViewer),
        setting_reading_mode: t(Str::PrefCategoryReadingMode),
        setting_orientation: t(Str::RotationType),
        setting_navigation: t(Str::PrefViewerNav),
        setting_tapping_inverted: t(Str::PrefReadWithTappingInverted),
        setting_navigate_pan: t(Str::PrefNavigatePan),
        setting_scale_type: t(Str::PrefImageScaleType),
        setting_landscape_zoom: t(Str::PrefLandscapeZoom),
        setting_zoom_start: t(Str::PrefZoomStart),
        setting_crop_borders: t(Str::PrefCropBorders),
        setting_side_padding: t(Str::PrefWebtoonSidePadding),
        setting_reader_theme: t(Str::PrefReaderTheme),
        setting_page_number: t(Str::PrefShowPageNumber),
        setting_seekbar: t(Str::PrefShowReaderSeekbar),
        setting_double_tap: t(Str::PrefDoubleTapToZoom),
        setting_fullscreen: t(Str::PrefFullscreen),
        setting_cutout: t(Str::PrefCutoutShort),
        setting_keep_screen_on: t(Str::PrefKeepScreenOn),
        setting_long_tap: t(Str::PrefReadWithLongTap),
        setting_page_transitions: t(Str::PrefPageTransitions),
        setting_volume_keys: t(Str::SettingsReadVolumePage),
        setting_volume_keys_inverted: t(Str::SettingsReadReverseVolume),
        setting_custom_brightness: t(Str::PrefCustomBrightness),
        setting_color_filter: t(Str::PrefCustomColorFilter),
        setting_color_filter_mode: t(Str::PrefColorFilterMode),
        setting_gray_scale: t(Str::PrefGrayscale),
        setting_inverted_colors: t(Str::PrefInvertedColors),
        options: options(catalog, sdk),
    }
}
