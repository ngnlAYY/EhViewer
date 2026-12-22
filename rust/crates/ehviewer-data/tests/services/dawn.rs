//! The daily check and its event notice.

use ehviewer_data::Error;
use ehviewer_preferences::preferences::Value;
use ehviewer_testing::Reply;

use crate::support::{Harness, NOW_MILLIS, TODAY, fixture, site};

const EVENT: &str = "<strong>Event &amp; reward</strong>";

fn news_requests(harness: &Harness) -> usize {
    harness
        .server
        .requests()
        .iter()
        .filter(|request| request.path() == "/news.php")
        .count()
}

/// The site with a news page whose event pane says `text`.
async fn announcing(text: &'static str, hide: bool) -> Harness {
    let entries = [("hide_hv_events", Value::Boolean(hide))];
    Harness::with(&entries, move |request| {
        if request.path() == "/news.php" {
            Reply::ok(fixture("news.html").replace(EVENT, text))
        } else {
            site(request)
        }
    })
    .await
}

#[tokio::test]
async fn the_monster_event_is_hidden_only_when_the_settings_say_so() {
    let monster = "You have encountered a monster! Fight";
    let hiding = announcing(monster, true).await;
    assert_eq!(hiding.data.check_dawn(true).await.unwrap(), None);
    let other = announcing("other", true).await;
    assert_eq!(
        other.data.check_dawn(true).await.unwrap().as_deref(),
        Some("other")
    );
    let showing = announcing(monster, false).await;
    assert_eq!(
        showing.data.check_dawn(true).await.unwrap().as_deref(),
        Some(monster)
    );
}

#[tokio::test]
async fn a_signed_in_account_checks_once_per_utc_day() {
    let harness = Harness::start().await;
    let notice = harness.data.check_dawn(true).await.unwrap();
    assert_eq!(notice.as_deref(), Some(EVENT));
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), TODAY);
    assert_eq!(harness.data.check_dawn(true).await.unwrap(), None);
    assert_eq!(news_requests(&harness), 1);
    harness.clock.set(NOW_MILLIS + 86_400_000);
    assert!(harness.data.check_dawn(true).await.unwrap().is_some());
    assert_eq!(news_requests(&harness), 2);
}

#[tokio::test]
async fn a_guest_does_not_check() {
    let harness = Harness::start().await;
    assert_eq!(harness.data.check_dawn(false).await.unwrap(), None);
    assert_eq!(news_requests(&harness), 0);
}

#[tokio::test]
async fn the_stored_sign_in_state_decides_over_the_session() {
    let out = Harness::with(&[("has_signed_in", Value::Boolean(false))], site).await;
    assert_eq!(out.data.check_dawn(true).await.unwrap(), None);
    assert_eq!(news_requests(&out), 0);
    let signed_in = Harness::with(&[("has_signed_in", Value::Boolean(true))], site).await;
    assert!(signed_in.data.check_dawn(false).await.unwrap().is_some());
}

#[tokio::test]
async fn news_without_an_event_keeps_the_day_unchecked() {
    let harness = Harness::with(&[], |request| {
        if request.path() == "/news.php" {
            Reply::ok(fixture("news.html").replace("eventpane", "other"))
        } else {
            site(request)
        }
    })
    .await;
    assert_eq!(harness.data.check_dawn(true).await.unwrap(), None);
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), 0);
}

#[tokio::test]
async fn a_hidden_event_still_counts_as_seen() {
    let harness = Harness::with(&[("hide_hv_events", Value::Boolean(true))], |request| {
        if request.path() == "/news.php" {
            Reply::ok(
                fixture("news.html")
                    .replace("Event &amp; reward", "You have encountered a monster!"),
            )
        } else {
            site(request)
        }
    })
    .await;
    assert_eq!(harness.data.check_dawn(true).await.unwrap(), None);
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), TODAY);
}

#[tokio::test]
async fn a_failed_news_read_is_the_engines_error() {
    let harness = Harness::offline().await;
    assert!(matches!(
        harness.data.check_dawn(true).await,
        Err(Error::Engine(_))
    ));
}
