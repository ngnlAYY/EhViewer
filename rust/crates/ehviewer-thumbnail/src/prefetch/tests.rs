use super::*;

#[test]
fn the_window_is_clamped_to_the_list() {
    assert_eq!(around(2, 5, 100), [Some(0), Some(7)]);
    assert_eq!(around(50, 5, 100), [Some(45), Some(55)]);
    assert_eq!(around(98, 5, 100), [Some(93), Some(99)]);
}

#[test]
fn an_empty_list_has_no_window() {
    assert_eq!(around(0, 5, 0), [None, None]);
}

#[test]
fn sprite_previews_look_further_ahead() {
    assert_eq!(preview_distance(true), 20);
    assert_eq!(preview_distance(false), 6);
    assert_eq!(DETAIL_LIST_DISTANCE, 5);
    assert_eq!(THUMB_LIST_DISTANCE, 10);
}
