use super::{BackTarget, MergedProgress, SwipeEdge, back_target, one_way_progress};

#[test]
fn back_goes_to_the_last_registered_surface() {
    for (nav, side, screen, pop, expected) in [
        (true, true, true, true, BackTarget::NavDrawer),
        (false, true, true, true, BackTarget::SideSheet),
        (false, false, true, true, BackTarget::Screen),
        (false, false, false, true, BackTarget::BackStack),
        (false, false, false, false, BackTarget::System),
    ] {
        assert_eq!(back_target(nav, side, screen, pop), expected);
    }
}

#[test]
fn a_one_way_gesture_is_positive_from_the_start_edge() {
    let double = |p: f32| p * 2.0;
    assert!((one_way_progress(0.25, SwipeEdge::Left, false, double) - 0.5).abs() < 1e-6);
    assert!((one_way_progress(0.25, SwipeEdge::Right, false, double) + 0.5).abs() < 1e-6);
    assert!((one_way_progress(0.25, SwipeEdge::Left, true, double) + 0.5).abs() < 1e-6);
    assert!((one_way_progress(0.25, SwipeEdge::Right, true, double) - 0.5).abs() < 1e-6);
}

#[test]
fn a_merged_value_heads_for_zero_while_enabled_and_one_while_disabled() {
    let mut value = MergedProgress::new(false);
    assert!((value.target() - 1.0).abs() < f32::EPSILON);
    assert_eq!(value.set_enabled(false), None);
    assert_eq!(value.set_enabled(true), Some(0.0));
    assert_eq!(value.set_enabled(true), None);
    assert_eq!(value.set_enabled(false), Some(1.0));
    assert!(MergedProgress::new(true).target().abs() < f32::EPSILON);
}

#[test]
fn a_merged_gesture_follows_the_progress_and_a_cancel_returns_to_zero() {
    let mut value = MergedProgress::new(true);
    assert!((value.follow_gesture(0.5, |p| p * p) - 0.25).abs() < 1e-6);
    assert_eq!(value.cancel_gesture(), Some(0.0));
    assert_eq!(value.cancel_gesture(), None);
}
