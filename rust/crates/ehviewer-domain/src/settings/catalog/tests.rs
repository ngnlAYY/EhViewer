use std::collections::HashSet;

use super::*;

#[test]
fn every_key_is_listed_once() {
    let keys: HashSet<_> = ALL.iter().map(|setting| setting.key).collect();
    assert_eq!(keys.len(), ALL.len());
    assert_eq!(ALL.len(), 100);
}

#[test]
fn defaults_are_the_values_a_fresh_install_reads() {
    assert_eq!(GALLERY_SITE.default, Default::Integer(0));
    assert_eq!(READ_CACHE_SIZE.default, Default::Integer(640));
    assert_eq!(DESKTOP_SITE.default, Default::Boolean(true));
    assert_eq!(RECENT_TOPLIST.default, Default::Text("11"));
    assert_eq!(RECENT_FAVORITE_CATEGORY.default, Default::Integer(-2));
    assert_eq!(DOWNLOAD_SORT_MODE.default, Default::Integer(5));
    assert_eq!(DISPLAY_NAME.default, Default::Unset);
    assert_eq!(CI_UPDATE_CHANNEL.default, Default::Derived);
    assert_eq!(CI_UPDATE_CHANNEL.key, "ci_update_channel");
}

#[test]
fn a_default_of_another_kind_reads_as_off_or_zero() {
    assert!(DESKTOP_SITE.default_flag());
    assert!(!SAVE_AS_CBZ.default_flag());
    assert!(!DOWNLOAD_DELAY.default_flag());
    assert_eq!(DOWNLOAD_DELAY.default_number(), 1000);
    assert_eq!(DESKTOP_SITE.default_number(), 0);
    assert_eq!(DISPLAY_NAME.default_number(), 0);
}

#[test]
fn a_favorites_category_has_a_title_and_a_count() {
    assert_eq!(favorite_title_key(3), "fav_cat_3");
    assert_eq!(favorite_title_default(3), "Favorites 3");
    assert_eq!(favorite_count_key(9), "fav_count_9");
}
