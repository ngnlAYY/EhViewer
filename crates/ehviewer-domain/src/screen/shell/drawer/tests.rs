use super::{
    HEADER_BOTTOM_PADDING_DP, ITEM_HORIZONTAL_PADDING_DP, Insets, NAV_CONTENT_INSETS,
    NAV_SHEET_INSETS, SIDE_SHEET_INSETS, blur_radius_dp, blur_radius_px, fraction,
    initial_closed_offset_px, nav_drawer_width_dp, nav_gestures_enabled,
    side_sheet_gestures_enabled, side_sheet_width_dp,
};

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn the_navigation_drawer_is_the_window_minus_56_dp_up_to_360_dp() {
    assert!(near(nav_drawer_width_dp(1000.0), 360.0));
    assert!(near(nav_drawer_width_dp(416.0), 360.0));
    assert!(near(nav_drawer_width_dp(400.0), 344.0));
    assert!(near(nav_drawer_width_dp(56.0), 0.0));
    assert!(near(nav_drawer_width_dp(20.0), 0.0));
}

#[test]
fn the_side_sheet_is_the_window_minus_112_dp_up_to_360_dp() {
    assert!(near(side_sheet_width_dp(1000.0), 360.0));
    assert!(near(side_sheet_width_dp(400.0), 288.0));
    assert!(near(side_sheet_width_dp(100.0), 0.0));
}

#[test]
fn a_fraction_clamps_between_the_endpoints() {
    assert!(near(fraction(-300.0, 0.0, -150.0), 0.5));
    assert!(near(fraction(-300.0, 0.0, -400.0), 0.0));
    assert!(near(fraction(-300.0, 0.0, 20.0), 1.0));
    assert!(fraction(-300.0, 0.0, f32::NAN).is_nan());
}

#[test]
fn the_blur_radius_rounds_from_0_to_10_dp() {
    assert_eq!(blur_radius_dp(0.0), 0);
    assert_eq!(blur_radius_dp(0.04), 0);
    assert_eq!(blur_radius_dp(0.05), 1);
    assert_eq!(blur_radius_dp(0.5), 5);
    assert_eq!(blur_radius_dp(0.96), 10);
    assert_eq!(blur_radius_dp(1.0), 10);
    assert_eq!(blur_radius_dp(f32::NAN), 0);
    assert!(near(blur_radius_px(0.5, 2.0), 10.0));
    assert!(near(blur_radius_px(0.0, 2.0), 0.0));
}

#[test]
fn a_closed_drawer_starts_one_maximum_width_off_screen() {
    assert!(near(initial_closed_offset_px(2.0), -720.0));
}

#[test]
fn the_navigation_gestures_need_a_registration_and_a_closed_side_sheet_unless_open() {
    for (enabled, side_closed, open, expected) in [
        (false, true, false, false),
        (true, true, false, true),
        (true, false, false, false),
        (false, true, true, true),
        (true, false, true, true),
    ] {
        assert_eq!(nav_gestures_enabled(enabled, side_closed, open), expected);
    }
}

#[test]
fn the_side_sheet_gestures_need_content_and_an_enabled_drawer() {
    assert!(side_sheet_gestures_enabled(true, true));
    assert!(!side_sheet_gestures_enabled(false, true));
    assert!(!side_sheet_gestures_enabled(true, false));
}

#[test]
fn the_sheets_keep_clear_of_their_own_system_bar_edges() {
    let only = |start, top, end, bottom| Insets {
        start,
        top,
        end,
        bottom,
    };
    assert_eq!(NAV_SHEET_INSETS, only(true, false, false, false));
    assert_eq!(NAV_CONTENT_INSETS, only(false, false, false, true));
    assert_eq!(SIDE_SHEET_INSETS, only(false, true, true, false));
    assert!(near(ITEM_HORIZONTAL_PADDING_DP, 12.0));
    assert!(near(HEADER_BOTTOM_PADDING_DP, 8.0));
}
