//! Exact comparisons: the values are generated constants.
#![allow(clippy::float_cmp)]

use super::{Duration, Easing, MotionScheme, Spec, Spring};

const fn spring(damping_ratio: f32, stiffness: f32) -> Spring {
    Spring {
        damping_ratio,
        stiffness,
    }
}

#[test]
fn expressive_springs() {
    let scheme = MotionScheme::expressive();
    assert_eq!(scheme.default_spatial, spring(0.8, 380.0));
    assert_eq!(scheme.fast_spatial, spring(0.6, 800.0));
    assert_eq!(scheme.slow_spatial, spring(0.8, 200.0));
    assert_eq!(scheme.default_effects, spring(1.0, 1600.0));
    assert_eq!(scheme.fast_effects, spring(1.0, 3800.0));
    assert_eq!(scheme.slow_effects, spring(1.0, 800.0));
}

#[test]
fn standard_springs() {
    let scheme = MotionScheme::standard();
    assert_eq!(scheme.default_spatial, spring(0.9, 700.0));
    assert_eq!(scheme.fast_spatial, spring(0.9, 1400.0));
    assert_eq!(scheme.slow_spatial, spring(0.9, 300.0));
    assert_eq!(scheme.default_effects, spring(1.0, 1600.0));
    assert_eq!(scheme.fast_effects, spring(1.0, 3800.0));
    assert_eq!(scheme.slow_effects, spring(1.0, 800.0));
}

#[test]
fn the_app_scheme_moves_with_the_default_effects_spring() {
    let app = MotionScheme::app();
    let expressive = MotionScheme::expressive();
    assert_eq!(app.default_spatial, expressive.default_effects);
    assert_eq!(app.default_spatial, spring(1.0, 1600.0));
    assert_eq!(app.fast_spatial, expressive.fast_spatial);
    assert_eq!(app.slow_spatial, expressive.slow_spatial);
    assert_eq!(app.default_effects, expressive.default_effects);
    assert_eq!(app.fast_effects, expressive.fast_effects);
    assert_eq!(app.slow_effects, expressive.slow_effects);
}

#[test]
fn every_spec_resolves() {
    let scheme = MotionScheme::standard();
    assert_eq!(Spec::ALL.len(), 6);
    let springs: Vec<_> = Spec::ALL.iter().map(|spec| scheme.spring(*spec)).collect();
    assert_eq!(
        springs,
        [
            scheme.default_spatial,
            scheme.fast_spatial,
            scheme.slow_spatial,
            scheme.default_effects,
            scheme.fast_effects,
            scheme.slow_effects,
        ]
    );
}

#[test]
fn durations_in_milliseconds() {
    assert_eq!(Duration::ALL.len(), 16);
    for (index, duration) in Duration::ALL.into_iter().enumerate() {
        assert_eq!(duration as usize, index);
        assert!(duration.name().starts_with("Duration"));
    }
    assert_eq!(Duration::ExtraLong1.millis(), 700.0);
    assert_eq!(Duration::ExtraLong4.millis(), 1000.0);
    assert_eq!(Duration::Long1.millis(), 450.0);
    assert_eq!(Duration::Medium2.millis(), 300.0);
    assert_eq!(Duration::Short1.millis(), 50.0);
    assert_eq!(Duration::Short4.millis(), 200.0);
}

#[test]
fn easings_are_cubic_bezier_control_points() {
    assert_eq!(Easing::ALL.len(), 10);
    for (index, easing) in Easing::ALL.into_iter().enumerate() {
        assert_eq!(easing as usize, index);
        assert!(easing.name().starts_with("Easing"));
        let [x1, y1, x2, y2] = easing.control_points();
        assert!((0.0..=1.0).contains(&x1) && (0.0..=1.0).contains(&x2));
        assert!(y1.is_finite() && y2.is_finite());
    }
    assert_eq!(Easing::Emphasized.control_points(), [0.2, 0.0, 0.0, 1.0]);
    assert_eq!(
        Easing::EmphasizedAccelerate.control_points(),
        [0.3, 0.0, 0.8, 0.15]
    );
    assert_eq!(
        Easing::EmphasizedDecelerate.control_points(),
        [0.05, 0.7, 0.1, 1.0]
    );
    assert_eq!(Easing::Linear.control_points(), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(
        Easing::StandardDecelerate.control_points(),
        [0.0, 0.0, 0.0, 1.0]
    );
}
