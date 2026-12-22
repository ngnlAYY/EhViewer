use std::path::PathBuf;

use ehviewer_preferences::store::PreferencesFile;
use ehviewer_testing::scratch;

use super::*;

const SHOW_GALLERY_PAGES: &str = catalog::SHOW_GALLERY_PAGES.key;
const COMMENT_THRESHOLD: &str = catalog::COMMENT_THRESHOLD.key;
const HIDE_HV_EVENTS: &str = catalog::HIDE_HV_EVENTS.key;
const HAS_SIGNED_IN: &str = catalog::HAS_SIGNED_IN.key;

fn path() -> PathBuf {
    scratch().join("settings.preferences_pb")
}

fn settings_with(entries: &[(&str, Value)]) -> Settings {
    let path = path();
    let mut file = PreferencesFile::new(&path);
    let current = file.read().unwrap();
    let mut next = current.clone();
    for (key, value) in entries {
        next.set((*key).to_owned(), value.clone());
    }
    file.update(&current, &next).unwrap();
    Settings::new(PreferencesFile::new(&path))
}

#[test]
fn absent_settings_read_as_their_defaults() {
    let settings = settings_with(&[]);
    assert_eq!(settings.gallery_site().unwrap(), GallerySite::Public);
    assert!(settings.show_gallery_pages().unwrap());
    assert_eq!(settings.comment_threshold().unwrap(), -100);
    assert!(!settings.hide_hv_events().unwrap());
    assert!(settings.has_signed_in(true).unwrap());
    assert!(!settings.has_signed_in(false).unwrap());
    assert_eq!(settings.last_dawn_days().unwrap(), 0);
    assert_eq!(settings.favorite_category(3).unwrap(), "Favorites 3");
    assert_eq!(settings.favorite_categories().unwrap().len(), 10);
    assert_eq!(settings.favorite_counts().unwrap(), vec![0; 10]);
    assert_eq!(settings.favorite_cloud_count().unwrap(), 0);
}

#[test]
fn stored_settings_are_read() {
    let settings = settings_with(&[
        (GALLERY_SITE, Value::Integer(1)),
        (SHOW_GALLERY_PAGES, Value::Boolean(false)),
        (COMMENT_THRESHOLD, Value::Integer(-5)),
        (HIDE_HV_EVENTS, Value::Boolean(true)),
        (HAS_SIGNED_IN, Value::Boolean(false)),
        ("fav_cat_2", Value::String("Books".to_owned())),
    ]);
    assert_eq!(settings.gallery_site().unwrap(), GallerySite::ExHentai);
    assert!(!settings.show_gallery_pages().unwrap());
    assert_eq!(settings.comment_threshold().unwrap(), -5);
    assert!(settings.hide_hv_events().unwrap());
    assert!(!settings.has_signed_in(true).unwrap());
    assert_eq!(settings.favorite_category(2).unwrap(), "Books");
}

#[test]
fn another_site_number_is_the_public_site() {
    let settings = settings_with(&[(GALLERY_SITE, Value::Integer(7))]);
    assert_eq!(settings.gallery_site().unwrap(), GallerySite::Public);
}

#[test]
fn a_value_of_another_type_is_named_by_its_key() {
    let settings = settings_with(&[
        (COMMENT_THRESHOLD, Value::String("x".to_owned())),
        (HIDE_HV_EVENTS, Value::Integer(1)),
        ("fav_cat_0", Value::Integer(1)),
    ]);
    assert!(matches!(
        settings.comment_threshold(),
        Err(Error::SettingType(key)) if key == COMMENT_THRESHOLD
    ));
    assert!(matches!(
        settings.hide_hv_events(),
        Err(Error::SettingType(_))
    ));
    assert!(matches!(
        settings.favorite_category(0),
        Err(Error::SettingType(_))
    ));
}

#[test]
fn the_last_dawn_day_is_stored() {
    let path = path();
    let settings = Settings::new(PreferencesFile::new(&path));
    settings.set_last_dawn_days(19_000).unwrap();
    assert_eq!(settings.last_dawn_days().unwrap(), 19_000);
    let reopened = Settings::new(PreferencesFile::new(&path));
    assert_eq!(reopened.last_dawn_days().unwrap(), 19_000);
}

#[test]
fn a_favorites_page_stores_names_counts_and_their_sum() {
    let settings = settings_with(&[]);
    let names: Vec<String> = (0..10).map(|slot| format!("Shelf {slot}")).collect();
    let counts: Vec<i32> = (1..=10).collect();
    settings.remember_favorites(&names, &counts).unwrap();
    assert_eq!(settings.favorite_categories().unwrap(), names);
    assert_eq!(settings.favorite_counts().unwrap(), counts);
    assert_eq!(settings.favorite_cloud_count().unwrap(), 55);
}

#[test]
fn the_cloud_count_wraps_like_a_32_bit_sum() {
    let settings = settings_with(&[]);
    let names = vec![String::new(); 10];
    let mut counts = vec![0; 10];
    counts[0] = i32::MAX;
    counts[1] = 1;
    settings.remember_favorites(&names, &counts).unwrap();
    assert_eq!(settings.favorite_cloud_count().unwrap(), i32::MIN);
}

#[test]
fn a_page_without_ten_categories_stores_nothing() {
    let settings = settings_with(&[]);
    let names = vec!["a".to_owned(); 9];
    assert!(matches!(
        settings.remember_favorites(&names, &[0; 10]),
        Err(Error::FavoriteCategories)
    ));
    let names = vec!["a".to_owned(); 10];
    assert!(matches!(
        settings.remember_favorites(&names, &[0; 11]),
        Err(Error::FavoriteCategories)
    ));
    assert_eq!(settings.favorite_category(0).unwrap(), "Favorites 0");
}

#[test]
fn an_unreadable_file_is_a_preferences_error() {
    let path = path();
    std::fs::write(&path, [0xff, 0xff, 0xff]).unwrap();
    let settings = Settings::new(PreferencesFile::new(&path));
    assert!(matches!(
        settings.gallery_site(),
        Err(Error::Preferences(_))
    ));
    assert!(matches!(
        settings.set_last_dawn_days(1),
        Err(Error::Preferences(_))
    ));
}

#[test]
fn settings_over_a_shared_handle_see_what_another_holder_writes() {
    let shared = SharedPreferences::new(path());
    let settings = Settings::new(shared.clone());
    assert_eq!(settings.last_dawn_days().unwrap(), 0);

    shared
        .change(|preferences| preferences.set("last_dawn_days".to_owned(), Value::Integer(19_700)))
        .unwrap();

    assert_eq!(settings.last_dawn_days().unwrap(), 19_700);
    settings.set_last_dawn_days(19_701).unwrap();
    assert_eq!(
        shared.with(Clone::clone).unwrap().get("last_dawn_days"),
        Some(&Value::Integer(19_701))
    );
}

#[test]
fn the_gallery_site_is_stored_by_its_number() {
    let settings = settings_with(&[]);
    settings.set_gallery_site(GallerySite::ExHentai).unwrap();
    assert_eq!(settings.gallery_site().unwrap(), GallerySite::ExHentai);
    assert_eq!(settings.number(catalog::GALLERY_SITE).unwrap(), 1);
    settings.set_gallery_site(GallerySite::Public).unwrap();
    assert_eq!(settings.gallery_site().unwrap(), GallerySite::Public);
    assert_eq!(settings.number(catalog::GALLERY_SITE).unwrap(), 0);
}

#[test]
fn ten_category_names_are_stored_without_counts() {
    let settings = settings_with(&[("fav_count_1", Value::Integer(7))]);
    let names: Vec<String> = (0..10).map(|slot| format!("Shelf {slot}")).collect();
    settings.remember_category_names(&names).unwrap();
    assert_eq!(settings.favorite_categories().unwrap(), names);
    assert_eq!(settings.favorite_counts().unwrap()[1], 7);

    let short = vec!["Only".to_owned(); 9];
    assert!(matches!(
        settings.remember_category_names(&short),
        Err(Error::FavoriteCategories)
    ));
    assert_eq!(settings.favorite_categories().unwrap(), names);
}

#[test]
fn an_unusable_gallery_site_is_the_public_site_when_a_site_is_required() {
    let settings = settings_with(&[(GALLERY_SITE, Value::String("x".to_owned()))]);
    assert_eq!(settings.gallery_site_or_default(), GallerySite::Public);
}

#[test]
fn a_typed_read_is_strict_or_falls_back_to_the_default() {
    let mut preferences = Preferences::default();
    assert_eq!(preferences.stored_number(catalog::THUMB_COLUMNS), Ok(None));
    assert_eq!(preferences.try_number(catalog::THUMB_COLUMNS), Ok(3));
    assert!(preferences.flag(catalog::SHOW_COMMENTS));
    assert_eq!(preferences.text(catalog::RECENT_TOPLIST), Some("11"));
    assert_eq!(preferences.text(catalog::DISPLAY_NAME), None);

    preferences.set(COMMENT_THRESHOLD.to_owned(), Value::Boolean(true));
    preferences.set(HIDE_HV_EVENTS.to_owned(), Value::Integer(1));
    preferences.set(
        catalog::RECENT_TOPLIST.key.to_owned(),
        Value::String("15".to_owned()),
    );
    assert_eq!(
        preferences.try_number(catalog::COMMENT_THRESHOLD),
        Err(WrongType(COMMENT_THRESHOLD))
    );
    assert_eq!(
        preferences.try_flag(catalog::HIDE_HV_EVENTS),
        Err(WrongType(HIDE_HV_EVENTS))
    );
    assert_eq!(preferences.number(catalog::COMMENT_THRESHOLD), -100);
    assert!(!preferences.flag(catalog::HIDE_HV_EVENTS));
    assert_eq!(preferences.text(catalog::RECENT_TOPLIST), Some("15"));
    assert_eq!(
        preferences.stored_text(catalog::HIDE_HV_EVENTS),
        Err(WrongType(HIDE_HV_EVENTS))
    );
}
