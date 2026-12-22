use reqwest::header::HeaderValue;

use super::*;

#[test]
fn lookups_ignore_case_and_return_the_first_value() {
    let mut map = HeaderMap::new();
    map.append("set-cookie", HeaderValue::from_static("a=1"));
    map.append("location", HeaderValue::from_static("/next"));
    map.append("set-cookie", HeaderValue::from_static("b=2"));
    map.append("x-bytes", HeaderValue::from_bytes(b"\xff").unwrap());
    let headers = Headers::new(map);
    assert_eq!(headers.get("LOCATION").as_deref(), Some("/next"));
    assert_eq!(headers.get("Set-Cookie").as_deref(), Some("a=1"));
    assert_eq!(headers.get("x-bytes").as_deref(), Some("\u{fffd}"));
    assert_eq!(headers.get("etag"), None);
}
