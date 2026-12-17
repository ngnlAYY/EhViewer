//! The reader's stored settings as typed values.

use ehviewer_domain::settings::catalog::{self, Default as Stored, Setting as Entry};

/// A reader setting that is a switch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Flag {
    /// The page number shows while the bars are hidden.
    ShowPageNumber,
    /// The bottom bar has a slider.
    ShowSeekbar,
    /// A double tap zooms.
    DoubleTapToZoom,
    /// The system bars hide.
    Fullscreen,
    /// The page uses the display cutout in fullscreen.
    CutoutShort,
    /// The screen stays on.
    KeepScreenOn,
    /// A long tap on a page opens its actions.
    LongTapAction,
    /// Pages turn with an animation.
    PageTransitions,
    /// The volume keys turn pages.
    VolumeKeys,
    /// The volume keys turn pages the other way round.
    VolumeKeysInverted,
    /// A tap pans a zoomed page before it turns.
    NavigateToPan,
    /// A landscape page zooms to fill the width.
    LandscapeZoom,
    /// Uniform page borders are cropped.
    CropBorders,
    /// The brightness is the reader's own.
    CustomBrightness,
    /// A color overlay shows.
    ColorFilter,
    /// Pages are gray.
    GrayScale,
    /// Page colors are inverted.
    InvertedColors,
    /// The navigation overlay shows to a user new to the reader.
    NavigationOverlayNewUser,
    /// The navigation overlay shows on every start.
    NavigationOverlayOnStart,
}

impl Flag {
    /// Every flag.
    pub const ALL: [Self; 19] = [
        Self::ShowPageNumber,
        Self::ShowSeekbar,
        Self::DoubleTapToZoom,
        Self::Fullscreen,
        Self::CutoutShort,
        Self::KeepScreenOn,
        Self::LongTapAction,
        Self::PageTransitions,
        Self::VolumeKeys,
        Self::VolumeKeysInverted,
        Self::NavigateToPan,
        Self::LandscapeZoom,
        Self::CropBorders,
        Self::CustomBrightness,
        Self::ColorFilter,
        Self::GrayScale,
        Self::InvertedColors,
        Self::NavigationOverlayNewUser,
        Self::NavigationOverlayOnStart,
    ];

    /// The stored setting.
    #[must_use]
    pub const fn entry(self) -> Entry {
        match self {
            Self::ShowPageNumber => catalog::SHOW_PAGE_NUMBER,
            Self::ShowSeekbar => catalog::SHOW_READER_SEEKBAR,
            Self::DoubleTapToZoom => catalog::DOUBLE_TAP_TO_ZOOM,
            Self::Fullscreen => catalog::FULLSCREEN,
            Self::CutoutShort => catalog::CUTOUT_SHORT,
            Self::KeepScreenOn => catalog::KEEP_SCREEN_ON,
            Self::LongTapAction => catalog::READER_LONG_TAP_ACTION,
            Self::PageTransitions => catalog::PAGE_TRANSITIONS,
            Self::VolumeKeys => catalog::READ_WITH_VOLUME_KEYS,
            Self::VolumeKeysInverted => catalog::READ_WITH_VOLUME_KEYS_INVERTED,
            Self::NavigateToPan => catalog::NAVIGATE_TO_PAN,
            Self::LandscapeZoom => catalog::LANDSCAPE_ZOOM,
            Self::CropBorders => catalog::CROP_BORDER,
            Self::CustomBrightness => catalog::CUSTOM_BRIGHTNESS,
            Self::ColorFilter => catalog::COLOR_FILTER,
            Self::GrayScale => catalog::GRAY_SCALE,
            Self::InvertedColors => catalog::INVERTED_COLORS,
            Self::NavigationOverlayNewUser => catalog::SHOW_NAVIGATION_OVERLAY_NEW_USER,
            Self::NavigationOverlayOnStart => catalog::SHOW_NAVIGATION_OVERLAY_ON_START,
        }
    }

    /// The value the flag reads as while none is stored.
    #[must_use]
    pub const fn default_value(self) -> bool {
        matches!(self.entry().default, Stored::Boolean(true))
    }
}

/// A reader setting that is a number.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Choice {
    /// The page background: 0 white, 1 black, 2 gray, 3 white or gray by the
    /// system's theme.
    ReaderTheme,
    /// The reading mode, 0 for the one the gallery's tags decide.
    ReadingMode,
    /// The screen orientation.
    Orientation,
    /// The tap layout of a pager.
    PagerNav,
    /// Which pager tap zones swap sides.
    PagerNavInverted,
    /// The tap layout of a webtoon.
    WebtoonNav,
    /// Which webtoon tap zones swap sides.
    WebtoonNavInverted,
    /// The side padding of a webtoon.
    WebtoonSidePadding,
    /// How a page is scaled.
    ImageScaleType,
    /// Where a zoomed page starts.
    ZoomStart,
    /// The custom brightness, from -75 to 100.
    BrightnessValue,
    /// The color of the overlay, as ARGB.
    ColorFilterValue,
    /// How the overlay blends.
    ColorFilterMode,
}

impl Choice {
    /// Every choice.
    pub const ALL: [Self; 13] = [
        Self::ReaderTheme,
        Self::ReadingMode,
        Self::Orientation,
        Self::PagerNav,
        Self::PagerNavInverted,
        Self::WebtoonNav,
        Self::WebtoonNavInverted,
        Self::WebtoonSidePadding,
        Self::ImageScaleType,
        Self::ZoomStart,
        Self::BrightnessValue,
        Self::ColorFilterValue,
        Self::ColorFilterMode,
    ];

    /// The stored setting.
    #[must_use]
    pub const fn entry(self) -> Entry {
        match self {
            Self::ReaderTheme => catalog::READER_THEME,
            Self::ReadingMode => catalog::READING_MODE,
            Self::Orientation => catalog::ORIENTATION_MODE,
            Self::PagerNav => catalog::READER_PAGER_NAV,
            Self::PagerNavInverted => catalog::READER_PAGER_NAV_INVERTED,
            Self::WebtoonNav => catalog::READER_WEBTOON_NAV,
            Self::WebtoonNavInverted => catalog::READER_WEBTOON_NAV_INVERTED,
            Self::WebtoonSidePadding => catalog::WEBTOON_SIDE_PADDING,
            Self::ImageScaleType => catalog::IMAGE_SCALE_TYPE,
            Self::ZoomStart => catalog::ZOOM_START,
            Self::BrightnessValue => catalog::CUSTOM_BRIGHTNESS_VALUE,
            Self::ColorFilterValue => catalog::COLOR_FILTER_VALUE,
            Self::ColorFilterMode => catalog::COLOR_FILTER_MODE,
        }
    }

    /// The value the choice reads as while none is stored.
    #[must_use]
    pub const fn default_value(self) -> i32 {
        match self.entry().default {
            Stored::Integer(value) => value,
            _ => 0,
        }
    }
}

/// One change of a reader setting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Setting {
    /// A switch.
    Flag(Flag, bool),
    /// A number.
    Choice(Choice, i32),
}

impl Setting {
    /// The setting with a brightness brought into -75 to 100 and a blend mode
    /// into 0 to 5.
    #[must_use]
    pub fn clamped(self) -> Self {
        match self {
            Self::Choice(Choice::BrightnessValue, value) => {
                Self::Choice(Choice::BrightnessValue, value.clamp(-75, 100))
            }
            Self::Choice(Choice::ColorFilterMode, value) => {
                Self::Choice(Choice::ColorFilterMode, value.clamp(0, 5))
            }
            other => other,
        }
    }
}

/// The reader's settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReaderSettings {
    flags: [bool; Flag::ALL.len()],
    choices: [i32; Choice::ALL.len()],
}

impl ReaderSettings {
    /// The settings as `flag` and `choice` read them.
    #[must_use]
    pub fn read(mut flag: impl FnMut(Flag) -> bool, mut choice: impl FnMut(Choice) -> i32) -> Self {
        Self {
            flags: Flag::ALL.map(&mut flag),
            choices: Choice::ALL.map(&mut choice),
        }
    }

    /// The settings while none is stored.
    #[must_use]
    pub fn defaults() -> Self {
        Self::read(Flag::default_value, Choice::default_value)
    }

    /// Whether the switch is on.
    #[must_use]
    pub fn flag(&self, flag: Flag) -> bool {
        self.flags[flag as usize]
    }

    /// The value of the choice.
    #[must_use]
    pub fn choice(&self, choice: Choice) -> i32 {
        self.choices[choice as usize]
    }

    /// Applies `setting`.
    pub fn apply(&mut self, setting: Setting) {
        match setting {
            Setting::Flag(flag, on) => self.flags[flag as usize] = on,
            Setting::Choice(choice, value) => self.choices[choice as usize] = value,
        }
    }
}
