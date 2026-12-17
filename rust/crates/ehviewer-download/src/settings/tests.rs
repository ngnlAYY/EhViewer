use std::time::Duration;

use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_spider::Config;

use super::Settings;
use crate::error::Error;
use crate::filter_mode::FilterMode;
use crate::sort_mode::{self, SortField, SortOrder};

fn stored(values: &[(&str, Value)]) -> Preferences {
    let mut preferences = Preferences::default();
    for (key, value) in values {
        preferences.set((*key).to_owned(), value.clone());
    }
    preferences
}

#[test]
fn absent_keys_read_as_the_defaults() {
    let settings = Settings::from_preferences(&Preferences::default()).unwrap();
    assert_eq!(settings.threads, 3);
    assert_eq!(settings.delay, Duration::from_secs(1));
    assert!(!settings.original_images && !settings.save_as_cbz && !settings.japanese_title);
    assert_eq!(settings.sort_mode, sort_mode::DEFAULT);
    assert_eq!(settings.filter_mode, FilterMode::Artist);
    assert_eq!(settings.timeout_speed_level, 6);
}

#[test]
fn stored_values_are_read() {
    let settings = Settings::from_preferences(&stored(&[
        ("download_thread_2", Value::Integer(5)),
        ("download_delay_3", Value::Integer(250)),
        ("download_origin_image", Value::Boolean(true)),
        ("save_as_cbz", Value::Boolean(true)),
        ("download_sort_mode", Value::Integer(16 | 2 << 1)),
        ("download_filter_mode", Value::Integer(0)),
        ("show_jpn_title", Value::Boolean(true)),
    ]))
    .unwrap();
    assert_eq!(settings.threads, 5);
    assert_eq!(settings.delay, Duration::from_millis(250));
    assert!(settings.original_images && settings.save_as_cbz && settings.japanese_title);
    assert_eq!(settings.sort_mode.field, SortField::Time);
    assert_eq!(settings.sort_mode.order, SortOrder::Ascending);
    assert!(settings.sort_mode.group);
    assert_eq!(settings.filter_mode, FilterMode::Custom);
}

#[test]
fn a_value_of_another_type_or_out_of_range_names_its_key() {
    for (key, value) in [
        ("download_thread_2", Value::Boolean(true)),
        ("save_as_cbz", Value::Integer(1)),
        ("download_delay_3", Value::Integer(-5)),
        ("download_filter_mode", Value::Integer(7)),
    ] {
        match Settings::from_preferences(&stored(&[(key, value)])) {
            Err(Error::Setting(named)) => assert_eq!(named, key),
            other => panic!("{key}: {other:?}"),
        }
    }
}

#[test]
fn the_spider_configuration_takes_the_download_settings() {
    let settings = Settings::from_preferences(&stored(&[
        ("download_thread_2", Value::Integer(0)),
        ("download_delay_3", Value::Integer(0)),
        ("download_origin_image", Value::Boolean(true)),
        ("timeout_speed_level", Value::Integer(4)),
    ]))
    .unwrap();
    let config = settings.spider_config(
        GallerySite::ExHentai,
        &Config {
            mpv_available: true,
            ..Config::new(GallerySite::Public)
        },
    );
    assert!(config.mpv_available);
    assert_eq!(config.site, GallerySite::ExHentai);
    assert_eq!(config.threads, 1);
    assert_eq!(config.delay, Duration::ZERO);
    assert!(config.download_original);
    assert_eq!(config.timeout_speed_level, 4);
    let many = Settings {
        threads: 8,
        ..settings
    };
    assert_eq!(
        many.spider_config(GallerySite::Public, &Config::new(GallerySite::Public))
            .threads,
        8
    );
}
