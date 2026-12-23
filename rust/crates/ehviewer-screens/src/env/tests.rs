use super::{Env, Failure};
use crate::testing::Host;

#[test]
fn a_host_without_a_webview_has_no_pages() {
    assert!(Host::new().web_pages().is_none());
}

#[test]
fn a_failure_is_its_text() {
    let failure = Failure::new("offline");
    assert_eq!(failure.message(), "offline");
    assert_eq!(failure.to_string(), "offline");
}
