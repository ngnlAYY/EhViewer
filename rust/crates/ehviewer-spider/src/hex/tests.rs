use super::{decode, encode};

#[test]
fn bytes_round_trip_through_hex() {
    assert_eq!(encode(&[0, 15, 16, 255]), "000f10ff");
    assert_eq!(decode("000f10FF"), Some(vec![0, 15, 16, 255]));
}

#[test]
fn text_that_is_not_digit_pairs_does_not_decode() {
    assert_eq!(decode("abc"), None);
    assert_eq!(decode("zz"), None);
    assert_eq!(decode("é"), None);
}
