use super::*;

fn response(status: u16, body: &[u8]) -> Response {
    Response::new(
        status,
        "http://127.0.0.1/".parse().unwrap(),
        Headers::default(),
        body.to_vec(),
    )
}

#[test]
fn success_is_the_2xx_range() {
    assert!(response(200, b"").is_success());
    assert!(response(299, b"").is_success());
    assert!(!response(199, b"").is_success());
    assert!(!response(302, b"").is_success());
}

#[test]
fn text_replaces_malformed_sequences() {
    assert_eq!(response(200, "héllo".as_bytes()).text(), "héllo");
    assert_eq!(response(200, b"a\xffb").text(), "a\u{fffd}b");
}
