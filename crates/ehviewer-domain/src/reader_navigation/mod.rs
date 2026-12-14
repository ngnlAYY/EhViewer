//! Discrete reader decisions: what opens, which reading mode and tap layout
//! apply, and what a tap, a key or a double tap does.
//!
//! Decoding, page state and animation belong to other modules and the caller;
//! this module only decides. Coordinates are fractions of the viewer's size.

use crate::InvalidInput;

/// Where the pages come from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    /// The site's pages.
    Pages,
    /// An archive.
    Archive,
    /// A folder of images.
    Directory,
}

/// What opening decides.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Entry {
    /// Whether the saved reading progress gives the first page.
    pub reads_progress: bool,
    /// Where the pages come from.
    pub source: Source,
}

/// Decides the entry for a gallery opened from `page` (`-1` to continue where
/// the user stopped): only page `-1` reads the saved progress. A gallery with
/// a downloaded archive opens it.
#[must_use]
pub fn gallery_entry(page: i32, archive: bool) -> Entry {
    Entry {
        reads_progress: page == -1,
        source: if archive {
            Source::Archive
        } else {
            Source::Pages
        },
    }
}

/// The entry for an archive file: it starts at the first page.
#[must_use]
pub fn archive_entry() -> Entry {
    Entry {
        reads_progress: false,
        source: Source::Archive,
    }
}

/// The entry for a folder of images: it starts at the first page.
#[must_use]
pub fn directory_entry() -> Entry {
    Entry {
        reads_progress: false,
        source: Source::Directory,
    }
}

/// A reading mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Pages turn left to right.
    LeftToRight,
    /// Pages turn right to left.
    RightToLeft,
    /// Pages turn top to bottom.
    Vertical,
    /// Pages scroll continuously, with no gap.
    Webtoon,
    /// Pages scroll continuously, with gaps.
    ContinuousVertical,
}

impl Mode {
    /// Whether the viewer lays its pages out vertically.
    #[must_use]
    pub fn is_vertical(self) -> bool {
        matches!(
            self,
            Self::Vertical | Self::Webtoon | Self::ContinuousVertical
        )
    }

    /// Whether the viewer scrolls continuously rather than turning pages.
    #[must_use]
    pub fn is_continuous(self) -> bool {
        matches!(self, Self::Webtoon | Self::ContinuousVertical)
    }

    /// Whether pages turn right to left.
    #[must_use]
    pub fn is_right_to_left(self) -> bool {
        self == Self::RightToLeft
    }
}

/// Picks the reading mode: the preference `1..=5` when it names one,
/// otherwise webtoon for a gallery with a tag ending in `webtoon` and right
/// to left for any other.
#[must_use]
pub fn mode(preference: i32, tags: &[&str]) -> Mode {
    match preference {
        1 => Mode::LeftToRight,
        2 => Mode::RightToLeft,
        3 => Mode::Vertical,
        4 => Mode::Webtoon,
        5 => Mode::ContinuousVertical,
        _ if tags.iter().any(|tag| tag.ends_with("webtoon")) => Mode::Webtoon,
        _ => Mode::RightToLeft,
    }
}

/// A tap layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    /// Previous on the left and top, next on the right and bottom.
    LShaped,
    /// Next on most of the screen, previous on the left.
    Kindlish,
    /// Next on both outer thirds, previous at the bottom centre.
    Edge,
    /// A left and a right zone.
    RightAndLeft,
    /// No zones.
    Disabled,
}

impl Layout {
    /// The layout the preference `1..=5` names; any other value picks the
    /// L-shaped layout for a vertical viewer and the left and right zones
    /// otherwise.
    #[must_use]
    pub fn from_preference(value: i32, vertical: bool) -> Self {
        match value {
            1 => Self::LShaped,
            2 => Self::Kindlish,
            3 => Self::Edge,
            4 => Self::RightAndLeft,
            5 => Self::Disabled,
            _ if vertical => Self::LShaped,
            _ => Self::RightAndLeft,
        }
    }
}

/// What a tap zone does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zone {
    /// Go to the previous page.
    Previous,
    /// Go to the next page.
    Next,
    /// Go left.
    Left,
    /// Go right.
    Right,
}

/// A rectangle in fractions of the viewer's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left edge, inclusive.
    pub left: f32,
    /// Top edge, inclusive.
    pub top: f32,
    /// Right edge, exclusive.
    pub right: f32,
    /// Bottom edge, exclusive.
    pub bottom: f32,
}

impl Rect {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    fn is_finite(&self) -> bool {
        [self.left, self.top, self.right, self.bottom]
            .iter()
            .all(|v| v.is_finite())
    }
}

/// A tap zone and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// What the zone does.
    pub zone: Zone,
    /// Where the zone is.
    pub rect: Rect,
}

/// The tap zones of a layout, mirrored horizontally and/or vertically when
/// the matching inversion is set. Earlier zones win where zones overlap.
#[must_use]
pub fn regions(layout: Layout, invert_horizontal: bool, invert_vertical: bool) -> Vec<Region> {
    let zones: &[(Zone, [f32; 4])] = match layout {
        Layout::LShaped => &[
            (Zone::Previous, [0.0, 0.33, 0.33, 0.66]),
            (Zone::Previous, [0.0, 0.0, 1.0, 0.33]),
            (Zone::Next, [0.66, 0.33, 1.0, 0.66]),
            (Zone::Next, [0.0, 0.66, 1.0, 1.0]),
        ],
        Layout::Kindlish => &[
            (Zone::Next, [0.33, 0.33, 1.0, 1.0]),
            (Zone::Previous, [0.0, 0.33, 0.33, 1.0]),
        ],
        Layout::Edge => &[
            (Zone::Next, [0.0, 0.0, 0.33, 1.0]),
            (Zone::Previous, [0.33, 0.66, 0.66, 1.0]),
            (Zone::Next, [0.66, 0.0, 1.0, 1.0]),
        ],
        Layout::RightAndLeft => &[
            (Zone::Left, [0.0, 0.0, 0.33, 1.0]),
            (Zone::Right, [0.66, 0.0, 1.0, 1.0]),
        ],
        Layout::Disabled => &[],
    };
    zones
        .iter()
        .map(|&(zone, [left, top, right, bottom])| {
            let (left, right) = if invert_horizontal {
                (1.0 - right, 1.0 - left)
            } else {
                (left, right)
            };
            let (top, bottom) = if invert_vertical {
                (1.0 - bottom, 1.0 - top)
            } else {
                (top, bottom)
            };
            Region {
                zone,
                rect: Rect {
                    left,
                    top,
                    right,
                    bottom,
                },
            }
        })
        .collect()
}

/// A page step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// Back one page.
    Previous,
    /// Forward one page.
    Next,
}

/// A side of the page a tap may pan toward.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// The left side.
    Left,
    /// The right side.
    Right,
}

/// What a tap does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tap {
    /// The page step, or `None` for the menu.
    pub step: Option<Step>,
    /// The side to pan toward first when the page has room to pan, before
    /// the step is taken.
    pub pan: Option<Side>,
}

/// Decides what a tap at (`x`, `y`) does. The first region that contains the
/// point decides; outside every region the menu opens. A webtoon steps
/// forward for the next and right zones and back for the others, and never
/// pans. Otherwise a right-to-left reader swaps the sides of the zones.
///
/// # Errors
/// Returns [`InvalidInput`] when a region has a coordinate that is not a
/// finite number.
pub fn tap(
    x: f32,
    y: f32,
    regions: &[Region],
    rtl: bool,
    webtoon: bool,
) -> Result<Tap, InvalidInput> {
    if !regions.iter().all(|region| region.rect.is_finite()) {
        return Err(InvalidInput);
    }
    let Some(zone) = regions
        .iter()
        .find(|region| region.rect.contains(x, y))
        .map(|region| region.zone)
    else {
        return Ok(Tap {
            step: None,
            pan: None,
        });
    };
    let tap = |step, pan| Tap {
        step: Some(step),
        pan,
    };
    Ok(if webtoon {
        tap(
            if matches!(zone, Zone::Next | Zone::Right) {
                Step::Next
            } else {
                Step::Previous
            },
            None,
        )
    } else {
        match zone {
            Zone::Previous => tap(
                Step::Previous,
                Some(if rtl { Side::Left } else { Side::Right }),
            ),
            Zone::Next => tap(Step::Next, Some(if rtl { Side::Right } else { Side::Left })),
            Zone::Left => tap(
                if rtl { Step::Next } else { Step::Previous },
                Some(Side::Right),
            ),
            Zone::Right => tap(
                if rtl { Step::Previous } else { Step::Next },
                Some(Side::Left),
            ),
        }
    })
}

/// Whether a pan takes the tap: the page has room to pan and more than one
/// unit of it remains in that direction. `remaining` is `None` when the page
/// cannot pan.
#[must_use]
pub fn pans(remaining: Option<f32>) -> bool {
    remaining.is_some_and(|remaining| remaining > 1.0)
}

/// A key the reader reacts to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    /// Any other key.
    Other,
    /// Up arrow or page up.
    Up,
    /// Down arrow or page down.
    Down,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
}

/// What a key does: arrows and page keys step on a press, and the volume keys
/// do when they are enabled, volume up going back unless they are inverted.
/// Releases and other keys do nothing.
#[must_use]
pub fn key_step(key: Key, down: bool, volume_keys: bool, inverted: bool) -> Option<Step> {
    if !down {
        return None;
    }
    match key {
        Key::Up => Some(Step::Previous),
        Key::Down => Some(Step::Next),
        Key::VolumeUp if volume_keys => Some(if inverted { Step::Next } else { Step::Previous }),
        Key::VolumeDown if volume_keys => Some(if inverted { Step::Previous } else { Step::Next }),
        _ => None,
    }
}

/// The page a step reaches, when there is one: back stops before the first
/// page and forward before `count`. The step from `current` wraps around at
/// the ends of `i32`.
#[must_use]
pub fn page_target(current: i32, count: i32, step: Step) -> Option<i32> {
    match step {
        Step::Previous => Some(current.wrapping_sub(1)).filter(|target| *target >= 0),
        Step::Next => Some(current.wrapping_add(1)).filter(|target| *target < count),
    }
}

/// Whether archive entries are sorted: for an archive without gallery info
/// and for a file whose name ends in `.zip` (compared case-sensitively).
#[must_use]
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "the suffix rule is case-sensitive"
)]
pub fn sorts_archive(has_info: bool, filename: &str) -> bool {
    !has_info || filename.ends_with(".zip")
}

/// What a double tap does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoubleTap {
    /// Nothing.
    Ignore,
    /// Reset the zoom.
    ResetZoom,
    /// Zoom in.
    ZoomIn,
}

/// Decides a double tap: nothing when the gesture is off or the page is not
/// ready (`zoom_fraction` is `None`), a reset when the page is zoomed by more
/// than 0.05 and a zoom in otherwise.
#[must_use]
pub fn double_tap(enabled: bool, zoom_fraction: Option<f32>) -> DoubleTap {
    match zoom_fraction {
        Some(fraction) if enabled => {
            if fraction > 0.05 {
                DoubleTap::ResetZoom
            } else {
                DoubleTap::ZoomIn
            }
        }
        _ => DoubleTap::Ignore,
    }
}

/// How the pager lays out its pages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PagerDirection {
    /// Whether the reader turns pages right to left.
    pub rtl: bool,
    /// Whether the layout is reversed against the platform's layout direction.
    pub reverse_layout: bool,
}

/// Decides the pager's direction. A vertical pager is never right to left;
/// otherwise the layout reverses when the reader's direction differs from the
/// platform's (`system_rtl`).
#[must_use]
pub fn pager_direction(rtl: bool, system_rtl: bool, vertical: bool) -> PagerDirection {
    PagerDirection {
        rtl: !vertical && rtl,
        reverse_layout: !vertical && rtl != system_rtl,
    }
}

#[cfg(test)]
mod tests;
