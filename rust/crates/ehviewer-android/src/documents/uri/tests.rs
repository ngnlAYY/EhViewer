use super::encode_uri_segment;

fn encoded(segment: &str) -> String {
    let mut out = String::from("p/");
    encode_uri_segment(&mut out, segment);
    out
}

#[test]
fn unreserved_characters_stay() {
    assert_eq!(encoded("aZ09_-!.~'()*"), "p/aZ09_-!.~'()*");
}

#[test]
fn every_other_byte_is_escaped() {
    assert_eq!(encoded("primary:a/b c%"), "p/primary%3Aa%2Fb%20c%25");
    assert_eq!(encoded("é"), "p/%C3%A9");
    assert_eq!(encoded(""), "p/");
}
