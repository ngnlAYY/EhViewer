//! The typed records of the reader screen's surface.

use ehviewer_domain::reader_navigation::{Key, Mode, Side, Zone};
use ehviewer_reader::picture::Size;
use ehviewer_screens::reader::{Blend, Choice, Flag, Move, Scroll, SettingsPage};

use super::super::rows::RowPatch;

/// The reading mode a reader shows its pages in.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderMode {
    /// A pager turning left to right.
    LeftToRight,
    /// A pager turning right to left.
    RightToLeft,
    /// A vertical pager.
    Vertical,
    /// Pages in a continuous column without gaps.
    Webtoon,
    /// Pages in a continuous column with gaps.
    ContinuousVertical,
}

impl From<Mode> for ReaderMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::LeftToRight => Self::LeftToRight,
            Mode::RightToLeft => Self::RightToLeft,
            Mode::Vertical => Self::Vertical,
            Mode::Webtoon => Self::Webtoon,
            Mode::ContinuousVertical => Self::ContinuousVertical,
        }
    }
}

/// What a page is doing.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PageState {
    /// Nothing is loading yet.
    Wait,
    /// The page downloads or decodes.
    Loading {
        /// The download's progress, from zero to one.
        progress: f32,
    },
    /// The page is decoded.
    Ready {
        /// Names the decoded image: a new image of the page has a new identity.
        image: u64,
        /// The size the image is laid out at: that of its pixels, or larger
        /// when the page has more of them.
        layout: PageSize,
        /// Whether [`Reader::page_sharper`](super::Reader::page_sharper) has
        /// more pixels than the image.
        sharper: bool,
        /// How long each frame shows, in milliseconds: one frame for a still
        /// image, the animation's frames otherwise.
        frame_millis: Vec<u32>,
        /// How many times the animation plays; `None` plays forever.
        plays: Option<u32>,
    },
    /// The page failed.
    Failed {
        /// Why, in the shell's locale.
        message: String,
    },
}

/// A size of a page's image in pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PageSize {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
}

impl From<Size> for PageSize {
    fn from(size: Size) -> Self {
        Self {
            width: size.width,
            height: size.height,
        }
    }
}

/// One page of the gallery or archive.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ReaderPage {
    /// The zero-based position.
    pub index: u32,
    /// Its state.
    pub state: PageState,
    /// The size it takes while it has no image: that of its image as last
    /// decoded, or of the nearest page that was decoded for a page that was
    /// not; `None` while no page was decoded.
    pub size: Option<PageSize>,
}

/// A tap zone of the layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum NavZone {
    /// The previous page.
    Previous,
    /// The next page.
    Next,
    /// The page to the left.
    Left,
    /// The page to the right.
    Right,
}

impl From<Zone> for NavZone {
    fn from(zone: Zone) -> Self {
        match zone {
            Zone::Previous => Self::Previous,
            Zone::Next => Self::Next,
            Zone::Left => Self::Left,
            Zone::Right => Self::Right,
        }
    }
}

/// A tap zone with its place as fractions of the viewer.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct NavRegion {
    /// What a tap in the zone does.
    pub zone: NavZone,
    /// The left edge.
    pub left: f32,
    /// The top edge.
    pub top: f32,
    /// The right edge.
    pub right: f32,
    /// The bottom edge.
    pub bottom: f32,
}

/// How the color overlay blends with the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum OverlayBlend {
    /// Over the page.
    Normal,
    /// Multiplied.
    Multiply,
    /// Screened.
    Screen,
    /// Overlaid.
    Overlay,
    /// The lighter of both.
    Lighten,
    /// The darker of both.
    Darken,
}

impl From<Blend> for OverlayBlend {
    fn from(blend: Blend) -> Self {
        match blend {
            Blend::Normal => Self::Normal,
            Blend::Multiply => Self::Multiply,
            Blend::Screen => Self::Screen,
            Blend::Overlay => Self::Overlay,
            Blend::Lighten => Self::Lighten,
            Blend::Darken => Self::Darken,
        }
    }
}

/// The color laid over the pages.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct OverlayColor {
    /// The color as ARGB.
    pub argb: u32,
    /// How it blends.
    pub blend: OverlayBlend,
}

/// The pages of an open gallery or archive.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent piece of view data"
)]
pub struct ReadingSnapshot {
    /// The title shown in the top bar.
    pub title: String,
    /// The reading mode.
    pub mode: ReaderMode,
    /// The pages `patch` places.
    pub pages: Vec<ReaderPage>,
    /// Where the pages go in the list the caller holds.
    pub patch: RowPatch,
    /// The slider's value, from one.
    pub slider: u32,
    /// How many moves the viewer was asked for since the reader opened: the
    /// viewer calls [`Reader::take_moves`](super::Reader::take_moves) when it
    /// changes.
    pub moves: u64,
    /// Whether the slider runs from right to left.
    pub reversed: bool,
    /// Whether the app bars show.
    pub bars: bool,
    /// Whether the tap zones show over the pages.
    pub overlay: bool,
    /// The tap zones of the current layout.
    pub regions: Vec<NavRegion>,
    /// Whether the page number shows.
    pub page_number: bool,
    /// Whether the bottom bar has a slider.
    pub seekbar: bool,
    /// The dimming of the custom brightness, from -75 to -1, while it dims.
    pub dimming: Option<i32>,
    /// The color overlay, while it is on.
    pub color: Option<OverlayColor>,
}

/// What shows in place of the pages.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ReaderBody {
    /// The pages are being opened.
    Opening,
    /// The pages cannot be opened.
    Failed {
        /// Why.
        message: String,
    },
    /// A locked archive; its dialog asks for the password.
    Locked,
    /// The pages.
    Reading {
        /// What the reader shows.
        reading: ReadingSnapshot,
    },
}

/// A page of the settings sheet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderSettingsPage {
    /// The reading mode, the orientation and the viewer's options.
    Mode,
    /// The general options.
    General,
    /// The brightness and the color filter.
    ColorFilter,
}

impl From<SettingsPage> for ReaderSettingsPage {
    fn from(page: SettingsPage) -> Self {
        match page {
            SettingsPage::Mode => Self::Mode,
            SettingsPage::General => Self::General,
            SettingsPage::ColorFilter => Self::ColorFilter,
        }
    }
}

impl From<ReaderSettingsPage> for SettingsPage {
    fn from(page: ReaderSettingsPage) -> Self {
        match page {
            ReaderSettingsPage::Mode => Self::Mode,
            ReaderSettingsPage::General => Self::General,
            ReaderSettingsPage::ColorFilter => Self::ColorFilter,
        }
    }
}

/// A dialog or sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderDialog {
    /// The archive asks for a password.
    Password {
        /// Why the last password was not taken, in the shell's locale.
        error: Option<String>,
        /// Whether a password is being checked.
        busy: bool,
    },
    /// The actions of a page.
    Page {
        /// The page.
        index: u32,
    },
    /// The settings sheet.
    Settings {
        /// The page it shows.
        page: ReaderSettingsPage,
    },
}

/// The reader's stored settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent stored setting"
)]
pub struct ReaderSettingsView {
    /// The page number shows while the bars are hidden.
    pub show_page_number: bool,
    /// The bottom bar has a slider.
    pub show_seekbar: bool,
    /// A double tap zooms.
    pub double_tap_to_zoom: bool,
    /// The system bars hide.
    pub fullscreen: bool,
    /// The page uses the display cutout in fullscreen.
    pub cutout_short: bool,
    /// The screen stays on.
    pub keep_screen_on: bool,
    /// A long tap on a page opens its actions.
    pub long_tap_action: bool,
    /// Pages turn with an animation.
    pub page_transitions: bool,
    /// The volume keys turn pages.
    pub volume_keys: bool,
    /// The volume keys turn pages the other way round.
    pub volume_keys_inverted: bool,
    /// A tap pans a zoomed page before it turns.
    pub navigate_to_pan: bool,
    /// A landscape page zooms to fill the width.
    pub landscape_zoom: bool,
    /// Uniform page borders are cropped.
    pub crop_borders: bool,
    /// The brightness is the reader's own.
    pub custom_brightness: bool,
    /// A color overlay shows.
    pub color_filter: bool,
    /// Pages are gray.
    pub gray_scale: bool,
    /// Page colors are inverted.
    pub inverted_colors: bool,
    /// The page background: 0 white, 1 black, 2 gray, 3 by the system's theme.
    pub reader_theme: i32,
    /// The reading mode preference, 0 for the one the gallery's tags decide.
    pub reading_mode: i32,
    /// The orientation preference.
    pub orientation: i32,
    /// The tap layout of a pager.
    pub pager_nav: i32,
    /// Which pager tap zones swap sides.
    pub pager_nav_inverted: i32,
    /// The tap layout of a webtoon.
    pub webtoon_nav: i32,
    /// Which webtoon tap zones swap sides.
    pub webtoon_nav_inverted: i32,
    /// The side padding of a webtoon, in percent of the width.
    pub webtoon_side_padding: i32,
    /// How a page is scaled.
    pub image_scale_type: i32,
    /// Where a zoomed page starts.
    pub zoom_start: i32,
    /// The custom brightness, from -75 to 100.
    pub brightness_value: i32,
    /// The color of the overlay, as ARGB.
    pub color_filter_value: u32,
    /// How the overlay blends.
    pub color_filter_mode: i32,
}

/// A reader setting that is a switch.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderFlag {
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
}

impl From<ReaderFlag> for Flag {
    fn from(flag: ReaderFlag) -> Self {
        match flag {
            ReaderFlag::ShowPageNumber => Self::ShowPageNumber,
            ReaderFlag::ShowSeekbar => Self::ShowSeekbar,
            ReaderFlag::DoubleTapToZoom => Self::DoubleTapToZoom,
            ReaderFlag::Fullscreen => Self::Fullscreen,
            ReaderFlag::CutoutShort => Self::CutoutShort,
            ReaderFlag::KeepScreenOn => Self::KeepScreenOn,
            ReaderFlag::LongTapAction => Self::LongTapAction,
            ReaderFlag::PageTransitions => Self::PageTransitions,
            ReaderFlag::VolumeKeys => Self::VolumeKeys,
            ReaderFlag::VolumeKeysInverted => Self::VolumeKeysInverted,
            ReaderFlag::NavigateToPan => Self::NavigateToPan,
            ReaderFlag::LandscapeZoom => Self::LandscapeZoom,
            ReaderFlag::CropBorders => Self::CropBorders,
            ReaderFlag::CustomBrightness => Self::CustomBrightness,
            ReaderFlag::ColorFilter => Self::ColorFilter,
            ReaderFlag::GrayScale => Self::GrayScale,
            ReaderFlag::InvertedColors => Self::InvertedColors,
        }
    }
}

/// A reader setting that is a number.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderChoice {
    /// The page background.
    ReaderTheme,
    /// The reading mode.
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

impl From<ReaderChoice> for Choice {
    fn from(choice: ReaderChoice) -> Self {
        match choice {
            ReaderChoice::ReaderTheme => Self::ReaderTheme,
            ReaderChoice::ReadingMode => Self::ReadingMode,
            ReaderChoice::Orientation => Self::Orientation,
            ReaderChoice::PagerNav => Self::PagerNav,
            ReaderChoice::PagerNavInverted => Self::PagerNavInverted,
            ReaderChoice::WebtoonNav => Self::WebtoonNav,
            ReaderChoice::WebtoonNavInverted => Self::WebtoonNavInverted,
            ReaderChoice::WebtoonSidePadding => Self::WebtoonSidePadding,
            ReaderChoice::ImageScaleType => Self::ImageScaleType,
            ReaderChoice::ZoomStart => Self::ZoomStart,
            ReaderChoice::BrightnessValue => Self::BrightnessValue,
            ReaderChoice::ColorFilterValue => Self::ColorFilterValue,
            ReaderChoice::ColorFilterMode => Self::ColorFilterMode,
        }
    }
}

/// A key the reader may take.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderKey {
    /// Up or page up.
    Up,
    /// Down or page down.
    Down,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
}

impl From<ReaderKey> for Key {
    fn from(key: ReaderKey) -> Self {
        match key {
            ReaderKey::Up => Self::Up,
            ReaderKey::Down => Self::Down,
            ReaderKey::VolumeUp => Self::VolumeUp,
            ReaderKey::VolumeDown => Self::VolumeDown,
        }
    }
}

/// What the viewer is asked to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderMove {
    /// Show page `index`.
    To {
        /// The page.
        index: u32,
    },
    /// Scroll a continuous reader by three quarters of its height.
    Scroll {
        /// Towards the last page when true.
        down: bool,
    },
    /// Pan the zoomed page toward a side.
    Pan {
        /// The right side when true.
        right: bool,
    },
}

impl From<Move> for ReaderMove {
    fn from(movement: Move) -> Self {
        match movement {
            Move::To(index) => Self::To {
                index: u32::try_from(index).unwrap_or(u32::MAX),
            },
            Move::Scroll(direction) => Self::Scroll {
                down: direction == Scroll::Down,
            },
            Move::Pan(side) => Self::Pan {
                right: side == Side::Right,
            },
        }
    }
}

/// What a double tap does.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ReaderDoubleTap {
    /// Nothing.
    Ignore,
    /// The zoom goes back to fit.
    ResetZoom,
    /// The page zooms in.
    ZoomIn,
}

/// How the pager lays out its pages.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PagerLayout {
    /// Whether the reader turns pages right to left.
    pub rtl: bool,
    /// Whether the layout is reversed against the platform's layout direction.
    pub reverse_layout: bool,
}
