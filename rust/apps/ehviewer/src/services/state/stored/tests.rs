use ehviewer_preferences::preferences::{Preferences, Value};

use super::{boolean, integer, optional_text, unsigned};
use crate::services::Error;

fn stored(key: &str, value: Value) -> Preferences {
    let mut preferences = Preferences::default();
    preferences.set(key.to_owned(), value);
    preferences
}

#[test]
fn an_absent_key_reads_as_its_default() {
    let empty = Preferences::default();
    assert_eq!(integer(&empty, "k", 4).unwrap(), 4);
    assert_eq!(unsigned(&empty, "k", 4).unwrap(), 4);
    assert!(boolean(&empty, "k", true).unwrap());
    assert_eq!(optional_text(&empty, "k").unwrap(), None);
}

#[test]
fn a_stored_value_of_the_right_type_is_read() {
    assert_eq!(integer(&stored("k", Value::Integer(9)), "k", 4).unwrap(), 9);
    assert_eq!(
        unsigned(&stored("k", Value::Integer(9)), "k", 4).unwrap(),
        9
    );
    assert!(!boolean(&stored("k", Value::Boolean(false)), "k", true).unwrap());
    assert_eq!(
        optional_text(&stored("k", Value::String("x".to_owned())), "k").unwrap(),
        Some("x".to_owned())
    );
}

#[test]
fn a_value_of_another_type_names_its_key() {
    let text = stored("k", Value::String("x".to_owned()));
    let number = stored("k", Value::Integer(1));
    assert!(matches!(integer(&text, "k", 0), Err(Error::Setting("k"))));
    assert!(matches!(unsigned(&text, "k", 0), Err(Error::Setting("k"))));
    assert!(matches!(
        boolean(&number, "k", false),
        Err(Error::Setting("k"))
    ));
    assert!(matches!(
        optional_text(&number, "k"),
        Err(Error::Setting("k"))
    ));
}

#[test]
fn a_negative_count_is_refused() {
    assert!(matches!(
        unsigned(&stored("k", Value::Integer(-1)), "k", 0),
        Err(Error::Setting("k"))
    ));
}
