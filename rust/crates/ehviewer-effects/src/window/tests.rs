use super::Brightness;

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
