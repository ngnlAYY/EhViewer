use super::*;

#[test]
fn the_file_name_carries_the_extension_of_the_key() {
    assert_eq!(file_name("ab/cd/key.webp").unwrap(), "thumb.webp");
    assert_eq!(file_name("a.b.PNG").unwrap(), "thumb.PNG");
}

#[test]
fn a_key_without_an_extension_has_no_file_name() {
    for key in ["none", "a.", "a. \u{a0}"] {
        assert!(matches!(file_name(key), Err(Error::NoExtension)), "{key:?}");
    }
}
