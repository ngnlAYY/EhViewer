use super::*;
use crate::jar::MemoryJar;

#[test]
fn a_certificate_that_is_not_der_fails_the_build() {
    let mut config = Config::new("141.0.1");
    config.extra_roots.push(b"not a certificate".to_vec());
    let error = Transport::new(config, Arc::new(MemoryJar::new())).err();
    assert!(matches!(error, Some(Error::Client(_))));
}

#[tokio::test]
async fn every_timeout_value_builds_a_client() {
    let mut config = Config::new("141.0.1");
    config.timeouts = Timeouts {
        request_millis: Some(1),
        connect_millis: Some(1),
        socket_millis: Some(1),
    };
    config.transfer_timeouts = config.timeouts;
    assert!(Transport::new(config, Arc::new(MemoryJar::new())).is_ok());
}

#[test]
fn response_headers_keep_order_and_repeated_names() {
    let mut map = HeaderMap::new();
    map.append("set-cookie", "a=1".parse().unwrap());
    map.append("etag", "x".parse().unwrap());
    map.append("set-cookie", "b=2".parse().unwrap());
    let headers = headers_of(&map);
    assert_eq!(
        headers.get_all("Set-Cookie").collect::<Vec<_>>(),
        ["a=1", "b=2"]
    );
    assert_eq!(headers.get("etag"), Some("x"));
}
