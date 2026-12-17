use super::{Brightness, Orientation};

#[test]
fn preferences_name_orientations() {
    let rows = [
        (0, Orientation::Default),
        (1, Orientation::Free),
        (2, Orientation::Portrait),
        (3, Orientation::Landscape),
        (4, Orientation::LockedPortrait),
        (5, Orientation::LockedLandscape),
        (6, Orientation::ReversePortrait),
        (7, Orientation::Default),
        (-1, Orientation::Default),
    ];
    for (value, expected) in rows {
        assert_eq!(Orientation::from_preference(value), expected, "{value}");
    }
}

#[test]
fn orientations_have_the_platform_constants() {
    let rows = [
        (Orientation::Default, -1),
        (Orientation::Free, -1),
        (Orientation::Portrait, 7),
        (Orientation::Landscape, 6),
        (Orientation::LockedPortrait, 1),
        (Orientation::LockedLandscape, 0),
        (Orientation::ReversePortrait, 9),
    ];
    for (orientation, flag) in rows {
        assert_eq!(orientation.flag(), flag, "{orientation:?}");
    }
}

#[test]
fn settings_name_brightnesses() {
    assert_eq!(Brightness::from_setting(-75), Brightness::Minimum);
    assert_eq!(Brightness::from_setting(-1), Brightness::Minimum);
    assert_eq!(Brightness::from_setting(0), Brightness::System);
    assert_eq!(Brightness::from_setting(1), Brightness::Percent(1));
    assert_eq!(Brightness::from_setting(100), Brightness::Percent(100));
    assert_eq!(Brightness::from_setting(250), Brightness::Percent(100));
}

#[test]
fn brightnesses_have_window_values() {
    assert!((Brightness::System.window_value() + 1.0).abs() < f32::EPSILON);
    assert!((Brightness::Minimum.window_value() - 0.01).abs() < f32::EPSILON);
    assert!((Brightness::Percent(50).window_value() - 0.5).abs() < f32::EPSILON);
    assert!((Brightness::Percent(100).window_value() - 1.0).abs() < f32::EPSILON);
}
