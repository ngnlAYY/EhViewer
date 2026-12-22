use super::FilterMode;

#[test]
fn flags_round_trip_and_unknown_flags_are_refused() {
    for mode in [FilterMode::Custom, FilterMode::Artist] {
        assert_eq!(FilterMode::from_flag(mode.flag()), Some(mode));
    }
    assert_eq!(FilterMode::from_flag(2), None);
    assert_eq!(FilterMode::from_flag(-1), None);
    assert_eq!(FilterMode::DEFAULT.flag(), 1);
}
