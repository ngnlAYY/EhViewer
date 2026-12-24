use super::*;
use crate::jar::MemoryJar;

#[test]
fn a_certificate_that_is_not_der_fails_the_build() {
    let mut config = Config::new("141.0.1");
    config.extra_roots.push(b"not a certificate".to_vec());
    let error = Transport::new(config, Arc::new(MemoryJar::new())).err();
    assert!(matches!(error, Some(Error::Client(_))));
}

#[derive(Debug)]
struct NoRoots;

impl TrustStore for NoRoots {
    fn certificates(&self, _wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String> {
        unreachable!("no connection is made")
    }
}

#[test]
fn a_root_the_checked_configuration_cannot_take_fails_the_build() {
    let mut config = Config::new("141.0.1");
    config.extra_roots.push(b"not a certificate".to_vec());
    config.trust_store = Some(Arc::new(NoRoots));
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
    config.transfer_timeout = Some(Duration::from_millis(1));
    assert!(Transport::new(config, Arc::new(MemoryJar::new())).is_ok());
}

#[test]
fn a_chrome_version_that_cannot_be_sent_has_no_user_agent() {
    let transport = Transport::new(Config::new("1\n"), Arc::new(MemoryJar::new())).unwrap();
    assert_eq!(transport.user_agent(), None);
    transport.follow_desktop_site(Arc::new(|| true));
    assert_eq!(transport.user_agent(), None);
}
