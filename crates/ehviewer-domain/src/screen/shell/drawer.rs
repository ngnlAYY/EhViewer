//! The navigation drawer and the side sheet: widths, gestures, blur and
//! insets.

/// The widest a drawer sheet grows, in dp.
pub const MAX_SHEET_WIDTH_DP: f32 = 360.0;
/// The window width the navigation drawer leaves uncovered, in dp.
pub const NAV_DRAWER_MARGIN_DP: f32 = 56.0;
/// The window width the side sheet leaves uncovered, in dp.
pub const SIDE_SHEET_MARGIN_DP: f32 = 112.0;
/// The horizontal padding of a drawer item, in dp.
pub const ITEM_HORIZONTAL_PADDING_DP: f32 = 12.0;
/// The padding below the drawer's header artwork, in dp.
pub const HEADER_BOTTOM_PADDING_DP: f32 = 8.0;
/// The blur radius at a fully open drawer, in dp.
pub const MAX_BLUR_RADIUS_DP: i32 = 10;

/// Which edges of the system bars a surface keeps clear of.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(clippy::struct_excessive_bools, reason = "one flag per window edge")]
pub struct Insets {
    /// The start edge.
    pub start: bool,
    /// The top edge.
    pub top: bool,
    /// The end edge.
    pub end: bool,
    /// The bottom edge.
    pub bottom: bool,
}

/// The navigation drawer sheet keeps clear of the start edge.
pub const NAV_SHEET_INSETS: Insets = Insets {
    start: true,
    top: false,
    end: false,
    bottom: false,
};
/// The navigation drawer's scrolling content keeps clear of the bottom edge.
pub const NAV_CONTENT_INSETS: Insets = Insets {
    start: false,
    top: false,
    end: false,
    bottom: true,
};
/// The side sheet keeps clear of the top and end edges.
pub const SIDE_SHEET_INSETS: Insets = Insets {
    start: false,
    top: true,
    end: true,
    bottom: false,
};

/// The width of the navigation drawer's sheet: the window width minus 56 dp,
/// at most 360 dp and never negative.
#[must_use]
pub fn nav_drawer_width_dp(window_width_dp: f32) -> f32 {
    (window_width_dp - NAV_DRAWER_MARGIN_DP).clamp(0.0, MAX_SHEET_WIDTH_DP)
}

/// The width of the side sheet: the window width minus 112 dp, at most 360 dp
/// and never negative.
#[must_use]
pub fn side_sheet_width_dp(window_width_dp: f32) -> f32 {
    (window_width_dp - SIDE_SHEET_MARGIN_DP).clamp(0.0, MAX_SHEET_WIDTH_DP)
}

/// Where the position `pos` lies between `a` and `b`, from 0 to 1.
#[must_use]
pub fn fraction(a: f32, b: f32, pos: f32) -> f32 {
    ((pos - a) / (b - a)).clamp(0.0, 1.0)
}

/// The blur radius, in whole dp from 0 to 10, at an open `fraction` of the
/// drawer. An unmeasured drawer (a NaN fraction) blurs nothing.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the rounded product lies in 0..=10"
)]
pub fn blur_radius_dp(fraction: f32) -> i32 {
    if fraction.is_nan() {
        return 0;
    }
    (MAX_BLUR_RADIUS_DP as f32 * fraction + 0.5).floor() as i32
}

/// The blur radius in pixels at `density` pixels per dp; the content blurs
/// only when it is not zero.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "the radius is at most 10 dp")]
pub fn blur_radius_px(fraction: f32, density: f32) -> f32 {
    blur_radius_dp(fraction) as f32 * density
}

/// The offset of a closed navigation drawer before its sheet is measured, in
/// pixels.
#[must_use]
pub fn initial_closed_offset_px(density: f32) -> f32 {
    -(MAX_SHEET_WIDTH_DP * density)
}

/// Whether the navigation drawer reacts to swipes: while a screen registered
/// for it and the side sheet is closed, and always while it is open so that
/// it can be swiped shut.
#[must_use]
pub const fn nav_gestures_enabled(
    drawer_enabled: bool,
    side_sheet_closed: bool,
    nav_drawer_open: bool,
) -> bool {
    (drawer_enabled && side_sheet_closed) || nav_drawer_open
}

/// Whether the side sheet reacts to swipes: while it has content and the
/// drawer is enabled.
#[must_use]
pub const fn side_sheet_gestures_enabled(has_content: bool, drawer_enabled: bool) -> bool {
    has_content && drawer_enabled
}

#[cfg(test)]
mod tests;
