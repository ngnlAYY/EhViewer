use std::sync::Arc;

use ehviewer_effects::request::Request;

use super::{Env, Failure};
use crate::testing::Host;

#[tokio::test]
async fn a_shared_host_is_a_host() {
    let host = Host::with_page();
    let shared: Arc<dyn Env> = host.clone();
    let again = Arc::new(shared);
    again
        .effects()
        .perform(Request::OpenUrl("https://e-hentai.org".to_owned()))
        .unwrap();
    assert_eq!(host.effects.requests().len(), 1);
    assert_eq!(again.copy_notice(), None);
    drop(host.take_events());
    assert_eq!(again.handle().spawn(async { 3 }).await.unwrap(), 3);
    assert!(again.web_pages().is_some());
    assert!(again.account().disable_desktop_site().is_ok());
    assert_eq!(again.lists().recent_toplist(), "11");
    assert!(again.details().signed_in());
    assert!(again.comments().filter_commenter("someone").is_ok());
    assert!(!again.transfers().prefers_japanese_title());
    assert_eq!(again.readers().now(), 1_000);
    let _ = again.searches();
    assert!(again.downloads().initialized());
    assert_eq!(again.favorites().recent_category(), -2);
    assert!(again.histories().options().show_pages);
    let _ = again.configuration();
    assert_eq!(again.filters().load().await.unwrap(), [] as [_; 0]);
    assert_eq!(again.libraries().libraries(), [] as [_; 0]);
}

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
