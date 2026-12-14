use super::{HeightClass, SizeClass, WidthClass, dp_from_px};

#[test]
fn widths_fall_into_the_largest_breakpoint_they_reach() {
    for (dp, min, class) in [
        (0.0, 0, WidthClass::Compact),
        (599.9, 0, WidthClass::Compact),
        (600.0, 600, WidthClass::Medium),
        (839.9, 600, WidthClass::Medium),
        (840.0, 840, WidthClass::Expanded),
        (1199.0, 840, WidthClass::Expanded),
        (1200.0, 1200, WidthClass::Expanded),
        (1600.0, 1600, WidthClass::Expanded),
        (5000.0, 1600, WidthClass::Expanded),
    ] {
        let size = SizeClass::from_dp(dp, 0.0);
        assert_eq!(size.min_width_dp(), min, "{dp}");
        assert_eq!(size.width_class(), class, "{dp}");
    }
}

#[test]
fn heights_fall_into_the_largest_breakpoint_they_reach() {
    for (dp, min, class) in [
        (479.9, 0, HeightClass::Compact),
        (480.0, 480, HeightClass::Medium),
        (899.9, 480, HeightClass::Medium),
        (900.0, 900, HeightClass::Expanded),
        (2000.0, 900, HeightClass::Expanded),
    ] {
        let size = SizeClass::from_dp(0.0, dp);
        assert_eq!(size.min_height_dp(), min, "{dp}");
        assert_eq!(size.height_class(), class, "{dp}");
    }
}

#[test]
fn a_negative_size_falls_into_the_first_breakpoint() {
    assert_eq!(SizeClass::from_dp(-5.0, -5.0), SizeClass::from_dp(0.0, 0.0));
}

#[test]
fn expanded_means_a_width_of_840_dp_or_more() {
    assert!(!SizeClass::from_dp(839.0, 2000.0).is_expanded());
    assert!(SizeClass::from_dp(840.0, 0.0).is_expanded());
    let size = SizeClass::from_dp(700.0, 500.0);
    assert!(size.is_width_at_least(600) && !size.is_width_at_least(840));
    assert!(size.is_height_at_least(480) && !size.is_height_at_least(900));
}

#[test]
fn pixels_convert_to_dp_by_the_density() {
    assert!((dp_from_px(1080, 2.5) - 432.0).abs() < f32::EPSILON);
}
