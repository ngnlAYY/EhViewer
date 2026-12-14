use ehviewer_preferences::preferences::{Preferences, Value};

use super::Startup;
use crate::services::Error;

fn preferences(entries: &[(&str, Value)]) -> Preferences {
    let mut preferences = Preferences::default();
    for (key, value) in entries {
        preferences.set((*key).to_owned(), value.clone());
    }
    preferences
}

#[test]
fn absent_keys_read_as_their_defaults() {
    assert_eq!(
        Startup::from_preferences(&Preferences::default()).unwrap(),
        Startup {
            read_cache_mib: 640,
            desktop_site: true,
            preload_pages: 5,
            hardware_threshold: 16384,
            crop_borders: false,
            japanese_title: false,
            request_news: false,
            request_news_time: 0,
            save_crash_log: true,
            media_scan: false,
        }
    );
}

#[test]
fn stored_values_replace_the_defaults() {
    let stored = preferences(&[
        ("read_cache_size_2", Value::Integer(2048)),
        ("desktop_site", Value::Boolean(false)),
        ("preload_image_2", Value::Integer(9)),
        ("hardware_bitmap_threshold", Value::Integer(4096)),
        ("crop_borders", Value::Boolean(true)),
        ("show_jpn_title", Value::Boolean(true)),
        ("request_news", Value::Boolean(true)),
        ("request_news_time", Value::Integer(7200)),
        ("save_crash_log", Value::Boolean(false)),
        ("media_scan", Value::Boolean(true)),
    ]);
    assert_eq!(
        Startup::from_preferences(&stored).unwrap(),
        Startup {
            read_cache_mib: 2048,
            desktop_site: false,
            preload_pages: 9,
            hardware_threshold: 4096,
            crop_borders: true,
            japanese_title: true,
            request_news: true,
            request_news_time: 7200,
            save_crash_log: false,
            media_scan: true,
        }
    );
}

#[test]
fn a_value_of_another_type_or_a_negative_count_names_its_key() {
    let wrong_type = preferences(&[("desktop_site", Value::Integer(1))]);
    assert!(matches!(
        Startup::from_preferences(&wrong_type),
        Err(Error::Setting("desktop_site"))
    ));
    let wrong_integer = preferences(&[("read_cache_size_2", Value::Boolean(true))]);
    assert!(matches!(
        Startup::from_preferences(&wrong_integer),
        Err(Error::Setting("read_cache_size_2"))
    ));
    let negative = preferences(&[("preload_image_2", Value::Integer(-1))]);
    assert!(matches!(
        Startup::from_preferences(&negative),
        Err(Error::Setting("preload_image_2"))
    ));
}
