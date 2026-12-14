use super::*;

#[test]
fn the_header_map_keeps_send_order_and_ends_with_the_form_type() {
    let mut headers = RequestHeaders::default();
    headers.append("Referer", "r");
    headers.append("Accept", "a");
    headers.append("Accept", "b");
    headers.append("Cookie", "c=1");
    let map = header_map(&headers, Some(FORM_CONTENT_TYPE)).unwrap();
    let order: Vec<_> = map
        .iter()
        .map(|(name, value)| (name.as_str(), value.to_str().unwrap()))
        .collect();
    assert_eq!(
        order,
        [
            ("referer", "r"),
            ("accept", "a"),
            ("accept", "b"),
            ("cookie", "c=1"),
            ("content-type", FORM_CONTENT_TYPE),
        ]
    );
    assert_eq!(header_map(&headers, None).unwrap().len(), 4);
}

#[test]
fn a_header_that_cannot_be_sent_is_an_error() {
    for (name, value) in [("Bad Name", "v"), ("Good", "line\nbreak")] {
        let mut headers = RequestHeaders::default();
        headers.append(name, value);
        assert!(matches!(
            header_map(&headers, None),
            Err(Error::InvalidHeader)
        ));
    }
}

#[test]
fn the_methods_map_to_the_client_methods() {
    assert_eq!(reqwest_method(Method::Get), reqwest::Method::GET);
    assert_eq!(reqwest_method(Method::Post), reqwest::Method::POST);
}
