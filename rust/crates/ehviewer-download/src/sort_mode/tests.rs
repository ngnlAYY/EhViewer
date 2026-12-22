use ehviewer_domain::settings::catalog::DOWNLOAD_SORT_MODE;

use super::{DEFAULT, SortMode, menu};

#[test]
fn the_default_mode_has_the_default_flag() {
    let flag = DOWNLOAD_SORT_MODE.default_number();
    assert_eq!(DEFAULT.encode(), flag);
    assert_eq!(SortMode::decode(flag), DEFAULT);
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
