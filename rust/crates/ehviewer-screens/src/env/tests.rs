use std::collections::HashSet;

use ehviewer_locks::Locked;

use super::{CheckScope, CheckStep, Env, Failure, Inherited};
use crate::testing::{Host, VersionCall};

#[tokio::test]
async fn the_scripted_versions_answer_as_a_test_describes_and_record_the_calls() {
    let host = Host::new();
    let versions = host.versions.clone();
    versions.newer.locked().insert(2);
    let inherited = Inherited {
        label: Some(None),
        earlier: Some((1, "earlier".to_owned())),
    };
    versions.inherited.locked().insert(2, inherited.clone());
    let port = Env::versions(&*host);
    assert_eq!(port.newer(&[1, 2]), HashSet::from([2]));
    assert_eq!(port.inherited(2), inherited);
    assert_eq!(port.inherited(3), Inherited::default());

    let steps = versions.expect_check();
    let mut feed = port.check(CheckScope::History);
    let step = CheckStep {
        done: 1,
        total: 1,
        refused: 0,
        newer: 1,
    };
    steps.send(Ok(step)).unwrap();
    assert_eq!(feed.next().await, Some(Ok(step)));
    drop(feed);
    assert!(steps.is_closed());

    port.follow(1, 2);
    port.adopt(2).await;
    assert_eq!(port.answer_replacement(1, 2, true).await, Ok(()));
    *versions.failure.locked() = Some(Failure::new("full"));
    assert_eq!(
        port.answer_replacement(1, 2, false).await,
        Err(Failure::new("full"))
    );
    assert_eq!(
        versions.calls(),
        [
            VersionCall::Check(CheckScope::History),
            VersionCall::Follow(1, 2),
            VersionCall::Adopt(2),
            VersionCall::Answer(1, 2, true),
            VersionCall::Answer(1, 2, false),
        ]
    );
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
