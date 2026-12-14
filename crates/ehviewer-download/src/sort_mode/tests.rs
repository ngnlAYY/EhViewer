use super::{DEFAULT, DEFAULT_FLAG, SortMode, menu};

#[test]
fn the_default_mode_has_the_default_flag() {
    assert_eq!(DEFAULT.encode(), DEFAULT_FLAG);
    assert_eq!(SortMode::decode(DEFAULT_FLAG), DEFAULT);
}

#[test]
fn every_menu_mode_survives_its_flag_with_and_without_grouping() {
    for mode in menu() {
        assert_eq!(SortMode::decode(mode.encode()), mode);
        let grouped = SortMode {
            group: true,
            ..mode
        };
        assert_eq!(SortMode::decode(grouped.encode()), grouped);
    }
    let mut flags: Vec<i32> = menu().iter().map(|mode| mode.encode()).collect();
    flags.sort_unstable();
    flags.dedup();
    assert_eq!(flags.len(), menu().len());
}
