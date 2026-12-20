use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::store::PreferencesFile;

use super::{AdvancedSearch, Remembered};
use crate::error::Error;

fn file(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "ehviewer-data-remembered-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory.join("Remembered.preferences_pb")
}

fn put(path: &std::path::Path, key: &str, value: Value) {
    let mut file = PreferencesFile::new(path);
    let current = file.read().unwrap();
    let mut next = current.clone();
    next.set(key.to_owned(), value);
    file.update(&current, &next).unwrap();
}

#[test]
fn nothing_is_stored_at_first_and_values_come_back() {
    let path = file("round-trip");
    let remembered = Remembered::new(PreferencesFile::new(&path));
    assert_eq!(remembered.search_category().unwrap(), None);
    assert_eq!(remembered.advanced_search().unwrap(), None);

    remembered.set_search_category(0x2ff).unwrap();
    let options = AdvancedSearch {
        min_rating: 3,
        from_page: 20,
        to_page: 100,
    };
    remembered.set_advanced_search(options).unwrap();
    let again = Remembered::new(PreferencesFile::new(&path));
    assert_eq!(again.search_category().unwrap(), Some(0x2ff));
    assert_eq!(again.advanced_search().unwrap(), Some(options));
}

#[test]
fn the_values_are_cbor_byte_arrays_under_the_screens_names() {
    let path = file("encoding");
    let remembered = Remembered::new(PreferencesFile::new(&path));
    remembered.set_search_category(0x3ff).unwrap();
    remembered
        .set_advanced_search(AdvancedSearch {
            min_rating: 2,
            from_page: 0,
            to_page: 0,
        })
        .unwrap();
    let preferences = PreferencesFile::new(&path).read().unwrap();
    assert_eq!(
        preferences.get("SearchCategory"),
        Some(&Value::Bytes(vec![0x19, 0x03, 0xff]))
    );
    let Some(Value::Bytes(bytes)) = preferences.get("AdvancedSearchOption") else {
        panic!("the options are stored as bytes");
    };
    let value: ciborium::Value = ciborium::from_reader(bytes.as_slice()).unwrap();
    let ciborium::Value::Map(map) = value else {
        panic!("the options are a map");
    };
    assert_eq!(map.len(), 3);
    assert_eq!(
        map.iter()
            .find(|(k, _)| k == &ciborium::Value::Text("minRating".to_owned()))
            .map(|(_, v)| v),
        Some(&ciborium::Value::Integer(2.into()))
    );
}

#[test]
fn a_map_with_fields_missing_reads_their_defaults() {
    let path = file("missing-fields");
    // An indefinite-length map with only the page range.
    put(
        &path,
        "AdvancedSearchOption",
        Value::Bytes([&[0xbf_u8, 0x68][..], b"fromPage", &[0x0a, 0xff]].concat()),
    );
    let remembered = Remembered::new(PreferencesFile::new(&path));
    assert_eq!(
        remembered.advanced_search().unwrap(),
        Some(AdvancedSearch {
            min_rating: 0,
            from_page: 10,
            to_page: 0,
        })
    );
}

#[test]
fn a_value_of_another_shape_is_refused() {
    let path = file("wrong");
    put(&path, "SearchCategory", Value::Integer(3));
    put(&path, "AdvancedSearchOption", Value::Bytes(vec![0xff]));
    let remembered = Remembered::new(PreferencesFile::new(&path));
    assert!(matches!(
        remembered.search_category(),
        Err(Error::SettingType(key)) if key == "SearchCategory"
    ));
    assert!(matches!(
        remembered.advanced_search(),
        Err(Error::SettingType(key)) if key == "AdvancedSearchOption"
    ));

    // Definite-length map with extra future field and wrong field type.
    let mut extra = Vec::new();
    let payload = ciborium::Value::Map(vec![
        (
            ciborium::Value::Text("minRating".to_owned()),
            ciborium::Value::Integer(4.into()),
        ),
        (
            ciborium::Value::Text("futureFlag".to_owned()),
            ciborium::Value::Bool(true),
        ),
    ]);
    ciborium::into_writer(&payload, &mut extra).unwrap();
    put(&path, "AdvancedSearchOption", Value::Bytes(extra));
    let fresh = Remembered::new(PreferencesFile::new(&path));
    assert_eq!(
        fresh.advanced_search().unwrap(),
        Some(AdvancedSearch {
            min_rating: 4,
            from_page: 0,
            to_page: 0,
        })
    );
}

#[test]
fn an_unreadable_file_is_a_preferences_error() {
    let path = file("unreadable");
    std::fs::write(&path, [0xff, 0xff, 0xff]).unwrap();
    let remembered = Remembered::new(PreferencesFile::new(&path));
    assert!(matches!(
        remembered.search_category(),
        Err(Error::Preferences(_))
    ));
    assert!(matches!(
        remembered.set_search_category(1),
        Err(Error::Preferences(_))
    ));
}
