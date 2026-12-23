use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

use super::{RETIRED, initialize};
use crate::services::Error;

fn settings(entries: &[(&str, Value)]) -> (tempfile::TempDir, SharedPreferences) {
    let directory = tempfile::tempdir().unwrap();
    let shared = SharedPreferences::deferred(directory.path().join("settings.preferences_pb"));
    shared
        .change(|preferences| {
            for (key, value) in entries {
                preferences.set((*key).to_owned(), value.clone());
            }
        })
        .unwrap();
    (directory, shared)
}

fn read(shared: &SharedPreferences) -> Preferences {
    shared.with(Clone::clone).unwrap()
}

#[test]
fn settings_that_need_no_repair_are_not_written() {
    let (_directory, shared) = settings(&[("download_filter_mode", Value::Integer(0))]);
    let before = read(&shared);
    initialize(&shared, "US").unwrap();
    assert_eq!(read(&shared), before);
}

#[test]
fn the_retired_switches_are_removed_and_the_others_stay() {
    let mut entries: Vec<(&str, Value)> = RETIRED
        .iter()
        .map(|key| (*key, Value::Boolean(true)))
        .collect();
    entries.push(("theme_2", Value::Integer(2)));
    let (_directory, shared) = settings(&entries);

    initialize(&shared, "US").unwrap();

    let preferences = read(&shared);
    assert!(RETIRED.iter().all(|key| preferences.get(key).is_none()));
    assert_eq!(preferences.get("theme_2"), Some(&Value::Integer(2)));
    // The repairs that follow add the recent label.
    assert_eq!(preferences.len(), 2);
}

#[test]
fn a_chinese_locale_turns_tag_translations_on_until_the_user_chooses() {
    let (_directory, shared) = settings(&[]);
    initialize(&shared, "CN").unwrap();
    assert_eq!(
        read(&shared).get("show_tag_translations"),
        Some(&Value::Boolean(true))
    );

    let (_directory, chosen) = settings(&[("show_tag_translations", Value::Boolean(false))]);
    initialize(&chosen, "CN").unwrap();
    assert_eq!(
        read(&chosen).get("show_tag_translations"),
        Some(&Value::Boolean(false))
    );
}

#[test]
fn a_missing_recent_label_is_reset_while_downloads_group_by_artist() {
    let (_directory, by_default) = settings(&[]);
    // The default grouping is by artist, which needs a label to be set.
    initialize(&by_default, "US").unwrap();
    assert_eq!(
        read(&by_default).get("recent_download_label"),
        Some(&Value::String(String::new()))
    );
}

#[test]
fn a_recent_label_is_left_alone_when_stored_or_when_grouping_is_custom() {
    let (_directory, stored) =
        settings(&[("recent_download_label", Value::String("reading".to_owned()))]);
    initialize(&stored, "US").unwrap();
    assert_eq!(
        read(&stored).get("recent_download_label"),
        Some(&Value::String("reading".to_owned()))
    );

    let (_directory, custom) = settings(&[("download_filter_mode", Value::Integer(0))]);
    initialize(&custom, "US").unwrap();
    assert_eq!(read(&custom).get("recent_download_label"), None);
}

#[test]
fn an_unknown_orientation_mode_is_removed_and_a_known_one_stays() {
    let (_directory, unknown) =
        settings(&[("pref_default_orientation_type_key", Value::Integer(7))]);
    initialize(&unknown, "US").unwrap();
    assert_eq!(
        read(&unknown).get("pref_default_orientation_type_key"),
        None
    );

    let (_directory, known) = settings(&[("pref_default_orientation_type_key", Value::Integer(6))]);
    initialize(&known, "US").unwrap();
    assert_eq!(
        read(&known).get("pref_default_orientation_type_key"),
        Some(&Value::Integer(6))
    );
}

#[test]
fn a_setting_of_another_type_names_its_key() {
    let (_directory, shared) = settings(&[("download_filter_mode", Value::Boolean(true))]);
    assert!(matches!(
        initialize(&shared, "US"),
        Err(Error::Setting("download_filter_mode"))
    ));
}

#[test]
fn an_unreadable_settings_file_is_a_settings_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.preferences_pb");
    std::fs::write(&path, [0xff_u8; 8]).unwrap();
    assert!(matches!(
        initialize(&SharedPreferences::deferred(path), "US"),
        Err(Error::Settings(_))
    ));
}
