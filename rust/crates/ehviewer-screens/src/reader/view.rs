//! What the reader screen shows.

use ehviewer_domain::reader_navigation::{Mode, Region, Side};
use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::Size;

use super::ReaderSettings;
use crate::env::Failure;

/// One page and what it is doing.
#[derive(Clone, Debug)]
pub struct PageView {
    /// The zero-based position of the page.
    pub index: usize,
    /// The page's state, with its decoded image once it has one.
    pub status: PageStatus,
    /// The size the page takes while it has no image: see
    /// [`stand_in_sizes`].
    pub size: Option<Size>,
}

/// The size each page takes on the screen while it has no image, from the
/// sizes of the images as last decoded (`None` for a page never decoded):
/// its own, or that of the nearest page that has one, the earlier of two as
/// near. The pages of a gallery mostly share their proportions, so a page
/// keeps its place when its first image comes. `None` while no page was
/// decoded.
#[must_use]
pub fn stand_in_sizes(decoded: &[Option<Size>]) -> Vec<Option<Size>> {
    let mut sizes = decoded.to_vec();
    let mut distances = vec![usize::MAX; decoded.len()];
    let mut nearest = None;
    for (index, size) in decoded.iter().enumerate() {
        nearest = size.map(|size| (index, size)).or(nearest);
        if let Some((from, size)) = nearest {
            sizes[index] = Some(size);
            distances[index] = index - from;
        }
    }
    nearest = None;
    for (index, size) in decoded.iter().enumerate().rev() {
        nearest = size.map(|size| (index, size)).or(nearest);
        if let Some((from, size)) = nearest
            && from - index < distances[index]
        {
            sizes[index] = Some(size);
        }
    }
    sizes
}

/// How the color overlay blends with the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Blend {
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

impl Blend {
    /// The mode the stored value names; any other value is [`Blend::Normal`].
    #[must_use]
    pub const fn from_setting(value: i32) -> Self {
        match value {
            1 => Self::Multiply,
            2 => Self::Screen,
            3 => Self::Overlay,
            4 => Self::Lighten,
            5 => Self::Darken,
            _ => Self::Normal,
        }
    }
}

/// The color laid over the pages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorOverlay {
    /// The color as ARGB.
    pub argb: u32,
    /// How it blends.
    pub blend: Blend,
}

/// The pages of an open gallery or archive.
#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent piece of view data"
)]
pub struct Reading {
    /// The title of the gallery or archive.
    pub title: String,
    /// The reading mode.
    pub mode: Mode,
    /// Every page, in order.
    pub pages: Vec<PageView>,
    /// The slider's value, from one.
    pub slider: usize,
    /// How many moves the viewer was asked for since the reader opened. It
    /// grows with each one, so a move changes the view even when nothing
    /// else does, and the viewer takes its moves when the number changes.
    pub moves: u64,
    /// Whether the slider runs from right to left.
    pub reversed: bool,
    /// Whether the app bars show.
    pub bars: bool,
    /// Whether the tap zones show over the pages.
    pub overlay: bool,
    /// The tap zones of the current layout.
    pub regions: Vec<Region>,
    /// Whether the page number shows.
    pub page_number: bool,
    /// Whether the app bars have a slider.
    pub seekbar: bool,
    /// The dimming of the custom brightness, from -75 to -1, while it dims.
    pub dimming: Option<i32>,
    /// The color overlay, while it is on.
    pub color: Option<ColorOverlay>,
}

/// A page of the settings sheet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsPage {
    /// The reading mode, the orientation and the viewer's options.
    Mode,
    /// The general options.
    General,
    /// The brightness and the color filter; the sheet shows no scrim over the
    /// pages.
    ColorFilter,
}

/// Why the password was not taken.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PasswordError {
    /// The password was empty.
    Empty,
    /// The archive did not accept it.
    Wrong,
    /// The archive could not check it; the failure says why.
    Failed(Failure),
}

/// A dialog or sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The archive asks for a password.
    Password {
        /// Why the last password was not taken.
        error: Option<PasswordError>,
        /// Whether a password is being checked.
        busy: bool,
    },
    /// The actions of a page.
    Page {
        /// The page.
        index: usize,
    },
    /// The settings sheet.
    Settings {
        /// The page it shows.
        page: SettingsPage,
    },
}

/// What the screen shows in place of the pages.
#[derive(Clone, Debug)]
pub enum Body {
    /// The pages are being opened.
    Opening,
    /// The pages cannot be opened; the failure says why.
    Failed(Failure),
    /// A locked archive; the dialog asks for its password.
    Locked,
    /// The pages.
    Reading(Box<Reading>),
}

/// A message about a page's action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The image cannot be saved.
    CannotSave,
    /// No app can take the image.
    NoActivity,
    /// The image was copied.
    Copied,
    /// Storage access was denied.
    PermissionDenied,
    /// The image was saved at `path`.
    Saved {
        /// Where the image is.
        path: String,
    },
}

/// What the screen shows.
#[derive(Clone, Debug)]
pub struct View {
    /// The body.
    pub body: Body,
    /// The dialog or sheet.
    pub dialog: Option<Dialog>,
    /// The message being shown.
    pub notice: Option<Notice>,
    /// The reader's settings.
    pub settings: ReaderSettings,
}

/// How far a key or a tap scrolls a continuous reader.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scroll {
    /// Towards the first page.
    Up,
    /// Towards the last page.
    Down,
}

/// What the viewer is asked to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Move {
    /// Show page `index`.
    To(usize),
    /// Scroll a continuous reader by three quarters of its height.
    Scroll(Scroll),
    /// Pan the zoomed page toward a side.
    Pan(Side),
}
