//! How large the reading rendition of a page is: what the viewer draws at
//! rest, when resampling to it saves enough.

use ehviewer_domain::reader_navigation::Mode;

use crate::picture::Size;

/// The scale type that shows a page inside the viewer.
const FIT_SCREEN: i32 = 1;
/// The scale type that covers the viewer with the page.
const STRETCH: i32 = 2;
/// The scale type that gives a page the width of the viewer.
const FIT_WIDTH: i32 = 3;
/// The scale type that gives a page the height of the viewer.
const FIT_HEIGHT: i32 = 4;
/// The scale type that draws a page at its own size.
const ORIGINAL_SIZE: i32 = 5;
/// The scale type that fits a landscape page to the height and any other to the
/// width.
const SMART_FIT: i32 = 6;

/// The most a pager zooms into a page, as a factor of its size under the scale
/// type; the viewer's `PAGER_MAX_ZOOM`.
const PAGER_MAX_ZOOM: u64 = 5;

/// A page of more bytes than this is resampled from a smaller surplus.
const LARGE_PAGE_BYTES: u64 = 24_000_000;

/// How the viewer shows pages, which decides the size of their
/// [reading rendition](super::Rendition::Reading).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct View {
    /// The size of the viewer in pixels, `None` while it is unknown.
    pub viewport: Option<Size>,
    /// The reading mode.
    pub mode: Mode,
    /// The scale type of a pager: 1 fits the screen, 2 stretches, 3 fits the
    /// width, 4 the height, 5 keeps the original size and 6 fits smartly; any
    /// other value fits the screen.
    pub scale_type: i32,
    /// Whether a pager that fits the screen zooms into a landscape page.
    pub landscape_zoom: bool,
}

impl Default for View {
    /// A viewer of unknown size, for which the reading rendition is the full
    /// one.
    fn default() -> Self {
        Self {
            viewport: None,
            mode: Mode::RightToLeft,
            scale_type: FIT_SCREEN,
            landscape_zoom: false,
        }
    }
}

/// A scale factor as a fraction.
#[derive(Clone, Copy)]
struct Factor {
    num: u64,
    den: u64,
}

impl Factor {
    fn min(self, other: Self) -> Self {
        if self.num * other.den <= other.num * self.den {
            self
        } else {
            other
        }
    }

    fn max(self, other: Self) -> Self {
        if self.num * other.den >= other.num * self.den {
            self
        } else {
            other
        }
    }
}

/// The short side of a `full` page as `view` draws it at rest, rounded up;
/// `None` when nothing bounds it.
fn drawn(full: Size, view: &View) -> Option<u64> {
    let viewport = view
        .viewport
        .filter(|viewport| viewport.width > 0 && viewport.height > 0)?;
    let width = Factor {
        num: viewport.width.into(),
        den: full.width.into(),
    };
    let height = Factor {
        num: viewport.height.into(),
        den: full.height.into(),
    };
    let landscape = full.width > full.height;
    let factor = if view.mode.is_continuous() {
        width
    } else {
        match view.scale_type {
            STRETCH => width.max(height),
            SMART_FIT if landscape => height,
            FIT_WIDTH | SMART_FIT => width,
            FIT_HEIGHT => height,
            ORIGINAL_SIZE => return None,
            FIT_SCREEN if view.landscape_zoom && landscape => {
                let fit = width.min(height);
                height.min(Factor {
                    num: fit.num * PAGER_MAX_ZOOM,
                    den: fit.den,
                })
            }
            _ => width.min(height),
        }
    };
    let short = u64::from(full.width.min(full.height));
    Some((short * factor.num).div_ceil(factor.den.max(1)))
}

/// The size the reading rendition of a `full` page is resampled to, or `None`
/// when it is the full one.
///
/// The short side of the result is what `view` draws at rest, and at least
/// `target_edge`. A page is resampled when its short side is 1.4 times that,
/// or 1.2 times when its pixels take more than 24 million bytes.
pub(super) fn reading_size(full: Size, target_edge: u32, view: &View) -> Option<Size> {
    let target = drawn(full, view)?.max(target_edge.into());
    let short = u64::from(full.width.min(full.height));
    let bytes = u64::from(full.width) * u64::from(full.height) * 4;
    let surplus = |fifths: u64| short * 5 >= target.saturating_mul(fifths);
    if short == 0 || !(surplus(7) || bytes > LARGE_PAGE_BYTES && surplus(6)) {
        return None;
    }
    let scale = |side: u32| {
        let scaled = (u64::from(side) * target + short / 2) / short;
        u32::try_from(scaled).unwrap_or(side).max(1)
    };
    Some(Size {
        width: scale(full.width),
        height: scale(full.height),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    fn view(viewport: Size, mode: Mode, scale_type: i32) -> View {
        View {
            viewport: Some(viewport),
            mode,
            scale_type,
            landscape_zoom: false,
        }
    }

    /// What the reading rendition of `source` measures on a `screen`, the
    /// source shrunk as the decoder shrinks it.
    fn reading(source: Size, screen: Size, mode: Mode) -> Option<Size> {
        let edge = screen.width * 4 / 3;
        let sample = super::super::sampling::sample_size(source.width, source.height, edge);
        let full = size(
            source.width.div_ceil(sample),
            source.height.div_ceil(sample),
        );
        reading_size(full, edge, &view(screen, mode, FIT_SCREEN))
    }

    #[test]
    fn a_continuous_column_resamples_the_pages_that_save_a_lot() {
        let (small, large) = (size(1080, 2400), size(1440, 3200));
        for (source, on_small, on_large) in [
            (size(1280, 1800), None, None),
            (size(2000, 2850), None, None),
            (
                size(2400, 3400),
                Some(size(1440, 2040)),
                Some(size(1920, 2720)),
            ),
            (
                size(2800, 4000),
                Some(size(1440, 2057)),
                Some(size(1920, 2743)),
            ),
            (size(4000, 5700), None, None),
            (size(6000, 8500), None, Some(size(1920, 2720))),
            (size(1600, 20_000), None, None),
        ] {
            for mode in [Mode::Webtoon, Mode::ContinuousVertical] {
                assert_eq!(reading(source, small, mode), on_small, "{source:?}");
                assert_eq!(reading(source, large, mode), on_large, "{source:?}");
            }
        }
    }

    #[test]
    fn a_column_draws_every_page_at_its_width_whatever_the_screen() {
        // A screen wider than high, where fitting a page would draw it
        // narrower.
        let column = view(size(1000, 500), Mode::Webtoon, ORIGINAL_SIZE);
        assert_eq!(
            reading_size(size(2800, 4000), 100, &column),
            Some(size(1000, 1429))
        );
    }

    #[test]
    fn a_pager_keeps_the_pixels_its_scale_type_draws() {
        let screen = size(1000, 2000);
        let target = |page: Size, scale_type: i32, landscape_zoom: bool| {
            let view = View {
                landscape_zoom,
                ..view(screen, Mode::LeftToRight, scale_type)
            };
            reading_size(page, 100, &view)
        };
        // Drawn 1000 wide when it fits the width, 1400 when it fits the
        // height.
        let portrait = size(2800, 4000);
        for scale_type in [0, FIT_SCREEN, FIT_WIDTH, SMART_FIT] {
            assert_eq!(target(portrait, scale_type, true), Some(size(1000, 1429)));
        }
        for scale_type in [STRETCH, FIT_HEIGHT] {
            assert_eq!(target(portrait, scale_type, false), Some(size(1400, 2000)));
        }
        // Drawn 500 high when it fits the screen or the width, 2000 when it
        // fits the height.
        let landscape = size(8000, 4000);
        for scale_type in [0, FIT_SCREEN, FIT_WIDTH] {
            assert_eq!(target(landscape, scale_type, false), Some(size(1000, 500)));
        }
        for scale_type in [STRETCH, FIT_HEIGHT, SMART_FIT] {
            assert_eq!(target(landscape, scale_type, false), Some(size(4000, 2000)));
        }
        assert_eq!(target(landscape, FIT_SCREEN, true), Some(size(4000, 2000)));
        // The zoom into a landscape page stops at five times its fitted size,
        // and only the scale type that fits the screen zooms.
        assert_eq!(
            target(size(40_000, 2000), FIT_SCREEN, true),
            Some(size(5000, 250))
        );
        assert_eq!(target(landscape, FIT_WIDTH, true), Some(size(1000, 500)));
        for page in [portrait, landscape] {
            assert_eq!(target(page, ORIGINAL_SIZE, true), None);
        }
    }

    #[test]
    fn a_page_is_resampled_from_the_surplus_that_pays() {
        let column = view(size(1000, 2000), Mode::Webtoon, FIT_SCREEN);
        // At most 24 million bytes: 1.4 times the target.
        assert_eq!(reading_size(size(1399, 2000), 1000, &column), None);
        assert_eq!(
            reading_size(size(1400, 2000), 1000, &column),
            Some(size(1000, 1429))
        );
        // 24 million bytes exactly, and one row more.
        assert_eq!(reading_size(size(1200, 5000), 1000, &column), None);
        assert_eq!(
            reading_size(size(1200, 5001), 1000, &column),
            Some(size(1000, 4168))
        );
        assert_eq!(reading_size(size(1199, 6000), 1000, &column), None);
        // The target box counts when the page is drawn smaller than it.
        assert_eq!(reading_size(size(1400, 2000), 1001, &column), None);
    }

    #[test]
    fn a_portrait_page_keeps_what_is_drawn_at_scale_one() {
        for screen in [size(1080, 2400), size(1440, 3200), size(2400, 1080)] {
            let edge = screen.width.min(screen.height) * 4 / 3;
            for full in [size(2800, 4000), size(3000, 3100), size(4000, 9000)] {
                for (mode, scale_type) in (0..=6)
                    .map(|scale_type| (Mode::Vertical, scale_type))
                    .chain([(Mode::Webtoon, FIT_SCREEN)])
                {
                    let view = view(screen, mode, scale_type);
                    let Some(reading) = reading_size(full, edge, &view) else {
                        continue;
                    };
                    assert_ne!(scale_type, ORIGINAL_SIZE);
                    assert!(u64::from(reading.width) >= drawn(full, &view).unwrap());
                    assert!(reading.width >= edge);
                }
            }
        }
    }

    #[test]
    fn an_unknown_viewport_keeps_the_full_page() {
        let page = size(8000, 12_000);
        assert_eq!(reading_size(page, 1440, &View::default()), None);
        for viewport in [size(0, 2000), size(1000, 0)] {
            let view = view(viewport, Mode::Webtoon, FIT_SCREEN);
            assert_eq!(reading_size(page, 1440, &view), None);
        }
    }
}
