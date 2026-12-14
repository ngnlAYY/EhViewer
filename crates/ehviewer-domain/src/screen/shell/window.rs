//! Window size classes: the width and height buckets of the window, in dp.

/// The width from which the window is at least medium.
pub const WIDTH_MEDIUM_DP: i32 = 600;
/// The width from which the window is expanded.
pub const WIDTH_EXPANDED_DP: i32 = 840;
/// The width from which the window is large.
pub const WIDTH_LARGE_DP: i32 = 1200;
/// The width from which the window is extra large.
pub const WIDTH_EXTRA_LARGE_DP: i32 = 1600;
/// The height from which the window is at least medium.
pub const HEIGHT_MEDIUM_DP: i32 = 480;
/// The height from which the window is expanded.
pub const HEIGHT_EXPANDED_DP: i32 = 900;

/// The lower bounds the width falls into.
const WIDTH_BREAKPOINTS: [i32; 5] = [
    0,
    WIDTH_MEDIUM_DP,
    WIDTH_EXPANDED_DP,
    WIDTH_LARGE_DP,
    WIDTH_EXTRA_LARGE_DP,
];
/// The lower bounds the height falls into.
const HEIGHT_BREAKPOINTS: [i32; 3] = [0, HEIGHT_MEDIUM_DP, HEIGHT_EXPANDED_DP];

/// A width bucket.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WidthClass {
    /// Narrower than 600 dp.
    Compact,
    /// From 600 dp to below 840 dp.
    Medium,
    /// 840 dp and wider.
    Expanded,
}

/// A height bucket.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeightClass {
    /// Lower than 480 dp.
    Compact,
    /// From 480 dp to below 900 dp.
    Medium,
    /// 900 dp and higher.
    Expanded,
}

/// The size class of a window: the largest width and height breakpoints its
/// size reaches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SizeClass {
    min_width_dp: i32,
    min_height_dp: i32,
}

impl SizeClass {
    /// The class of a window `width_dp` wide and `height_dp` high.
    #[must_use]
    pub fn from_dp(width_dp: f32, height_dp: f32) -> Self {
        Self {
            min_width_dp: largest_reached(&WIDTH_BREAKPOINTS, width_dp),
            min_height_dp: largest_reached(&HEIGHT_BREAKPOINTS, height_dp),
        }
    }

    /// The width breakpoint the window reaches.
    #[must_use]
    pub const fn min_width_dp(self) -> i32 {
        self.min_width_dp
    }

    /// The height breakpoint the window reaches.
    #[must_use]
    pub const fn min_height_dp(self) -> i32 {
        self.min_height_dp
    }

    /// The width bucket.
    #[must_use]
    pub const fn width_class(self) -> WidthClass {
        if self.min_width_dp >= WIDTH_EXPANDED_DP {
            WidthClass::Expanded
        } else if self.min_width_dp >= WIDTH_MEDIUM_DP {
            WidthClass::Medium
        } else {
            WidthClass::Compact
        }
    }

    /// The height bucket.
    #[must_use]
    pub const fn height_class(self) -> HeightClass {
        if self.min_height_dp >= HEIGHT_EXPANDED_DP {
            HeightClass::Expanded
        } else if self.min_height_dp >= HEIGHT_MEDIUM_DP {
            HeightClass::Medium
        } else {
            HeightClass::Compact
        }
    }

    /// Whether the width reaches `breakpoint_dp`.
    #[must_use]
    pub const fn is_width_at_least(self, breakpoint_dp: i32) -> bool {
        self.min_width_dp >= breakpoint_dp
    }

    /// Whether the height reaches `breakpoint_dp`.
    #[must_use]
    pub const fn is_height_at_least(self, breakpoint_dp: i32) -> bool {
        self.min_height_dp >= breakpoint_dp
    }

    /// Whether the width is expanded.
    #[must_use]
    pub const fn is_expanded(self) -> bool {
        self.is_width_at_least(WIDTH_EXPANDED_DP)
    }
}

/// The dp a length of `px` pixels spans at `density` pixels per dp.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "window sizes are far below the 2^24 pixels an f32 holds exactly"
)]
pub fn dp_from_px(px: i32, density: f32) -> f32 {
    px as f32 / density
}

/// The largest breakpoint that `dp` reaches; the first one when it reaches none.
fn largest_reached(breakpoints: &[i32], dp: f32) -> i32 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "breakpoints are small integers an f32 holds exactly"
    )]
    breakpoints
        .iter()
        .copied()
        .filter(|&breakpoint| dp >= breakpoint as f32)
        .max()
        .unwrap_or(breakpoints[0])
}

#[cfg(test)]
mod tests;
