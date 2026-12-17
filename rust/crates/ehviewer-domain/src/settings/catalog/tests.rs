use std::collections::HashSet;

use super::*;

#[test]
fn every_key_is_listed_once() {
    let keys: HashSet<_> = ALL.iter().map(|setting| setting.key).collect();
    assert_eq!(keys.len(), ALL.len());
    assert_eq!(ALL.len(), 101);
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
fn a_favorites_category_has_a_title_and_a_count() {
    assert_eq!(
        favorite_title(3),
        Some(("fav_cat_3".to_owned(), "Favorites 3".to_owned()))
    );
    assert_eq!(favorite_count(9), Some("fav_count_9".to_owned()));
    assert_eq!(favorite_title(10), None);
    assert_eq!(favorite_count(10), None);
}
