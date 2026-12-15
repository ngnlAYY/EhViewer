use std::path::PathBuf;

use ehviewer_http::Route;
use ehviewer_reader::decode::Device;
use ehviewer_storage::writer::{JournalMode, Platform};

use super::{Environment, Package};

fn environment(locale: &str) -> Environment {
    Environment {
        files: PathBuf::from("files"),
        databases: PathBuf::from("databases"),
        cache: PathBuf::from("cache"),
        external_files: None,
        external_cache: None,
        downloads: PathBuf::from("downloads"),
        chrome_version: "140.0.0.0".to_owned(),
        routes: Vec::<Route>::new(),
        database: Platform {
            journal: JournalMode::WriteAheadLogging,
            page_size: 4096,
            locale: locale.to_owned(),
        },
        device: Device {
            sdk: 0,
            screen_width: 1,
            screen_height: 1,
        },
        low_ram: false,
        app_max_memory: 0,
        total_memory: 0,
        package: Package {
            name: "example".to_owned(),
            version_name: "1".to_owned(),
            version_code: 1,
        },
        device_info: String::new(),
    }
}

#[test]
fn the_country_is_the_second_part_of_the_locale() {
    assert_eq!(environment("zh_CN").country(), "CN");
    assert_eq!(environment("zh_CN_#Hans").country(), "CN");
    assert_eq!(environment("en_US").country(), "US");
}

#[test]
fn a_locale_without_a_country_has_an_empty_one() {
    assert_eq!(environment("en").country(), "");
    assert_eq!(environment("").country(), "");
    assert_eq!(environment("zh__#Hans").country(), "");
}
