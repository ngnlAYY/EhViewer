//! The stored filters and the comment filtering.

use ehviewer_data::Error;
use ehviewer_domain::contracts::GalleryComment;
use ehviewer_net::gallery::detail;
use ehviewer_preferences::preferences::Value;
use ehviewer_storage::lists::{Filter, FilterMode};

use crate::support::{Harness, fixture};

fn filter(mode: FilterMode, text: &str) -> Filter {
    Filter {
        mode,
        text: text.to_owned(),
        enable: true,
        id: None,
    }
}

/// The comment of the detail fixture: score -7 by `Alice & Bob`.
fn comment() -> GalleryComment {
    detail::parse(&fixture("gallery_detail.html"))
        .unwrap()
        .comments
        .comments
        .remove(0)
}

#[tokio::test]
async fn a_filter_is_stored_once_and_listed_with_its_id() {
    let harness = Harness::start().await;
    let stored = harness
        .data
        .add_filter(&filter(FilterMode::Tag, "artist:sample"))
        .unwrap()
        .unwrap();
    assert!(stored.id.is_some());
    assert_eq!(
        harness
            .data
            .add_filter(&filter(FilterMode::Tag, "artist:sample"))
            .unwrap(),
        None
    );
    assert!(
        harness
            .data
            .add_filter(&filter(FilterMode::Title, "artist:sample"))
            .unwrap()
            .is_some()
    );
    assert_eq!(harness.data.filters().unwrap().len(), 2);
    assert_eq!(harness.data.filters().unwrap()[0], stored);
}

#[tokio::test]
async fn toggling_flips_the_stored_enabled_state() {
    let harness = Harness::start().await;
    let stored = harness
        .data
        .add_filter(&filter(FilterMode::Uploader, "someone"))
        .unwrap()
        .unwrap();
    let off = harness.data.toggle_filter(&stored).unwrap();
    assert!(!off.enable);
    assert!(!harness.data.filters().unwrap()[0].enable);
    let on = harness.data.toggle_filter(&off).unwrap();
    assert!(on.enable);
    assert!(harness.data.filters().unwrap()[0].enable);
}

#[tokio::test]
async fn a_deleted_filter_is_gone() {
    let harness = Harness::start().await;
    let stored = harness
        .data
        .add_filter(&filter(FilterMode::Comment, "x"))
        .unwrap()
        .unwrap();
    harness.data.delete_filter(&stored).unwrap();
    assert!(harness.data.filters().unwrap().is_empty());
}

#[tokio::test]
async fn every_filter_mode_survives_the_trip_through_the_database() {
    let harness = Harness::start().await;
    for (mode, text) in [
        (FilterMode::Title, "a"),
        (FilterMode::Uploader, "b"),
        (FilterMode::Tag, "c"),
        (FilterMode::TagNamespace, "d"),
        (FilterMode::Commenter, "e"),
        (FilterMode::Comment, "f"),
    ] {
        harness.data.add_filter(&filter(mode, text)).unwrap();
    }
    let modes: Vec<FilterMode> = harness
        .data
        .filters()
        .unwrap()
        .iter()
        .map(|f| f.mode)
        .collect();
    assert_eq!(modes.len(), 6);
    assert_eq!(modes[5], FilterMode::Comment);
}

#[tokio::test]
async fn comments_stay_without_filters() {
    let harness = Harness::start().await;
    let kept = harness.data.filter_comments(vec![comment()]).unwrap();
    assert_eq!(kept.len(), 1);
}

#[tokio::test]
async fn a_score_at_or_below_the_threshold_drops_a_comment() {
    let harness = Harness::with(
        &[("comment_threshold", Value::Integer(-7))],
        crate::support::site,
    )
    .await;
    assert!(
        harness
            .data
            .filter_comments(vec![comment()])
            .unwrap()
            .is_empty()
    );
    let above = Harness::with(
        &[("comment_threshold", Value::Integer(-8))],
        crate::support::site,
    )
    .await;
    assert_eq!(
        above.data.filter_comments(vec![comment()]).unwrap().len(),
        1
    );
}

#[tokio::test]
async fn a_comment_of_the_uploader_always_stays() {
    let harness = Harness::with(
        &[("comment_threshold", Value::Integer(100))],
        crate::support::site,
    )
    .await;
    harness
        .data
        .add_filter(&filter(FilterMode::Commenter, "Alice & Bob"))
        .unwrap();
    let mut uploader = comment();
    uploader.uploader = true;
    assert_eq!(
        harness.data.filter_comments(vec![uploader]).unwrap().len(),
        1
    );
}

#[tokio::test]
async fn an_enabled_commenter_filter_drops_that_commenters_comments() {
    let harness = Harness::start().await;
    let stored = harness
        .data
        .add_filter(&filter(FilterMode::Commenter, "Alice & Bob"))
        .unwrap()
        .unwrap();
    assert!(
        harness
            .data
            .filter_comments(vec![comment()])
            .unwrap()
            .is_empty()
    );
    harness.data.toggle_filter(&stored).unwrap();
    assert_eq!(
        harness.data.filter_comments(vec![comment()]).unwrap().len(),
        1
    );
}

#[tokio::test]
async fn a_comment_filter_drops_comments_its_expression_finds_in() {
    let harness = Harness::start().await;
    harness
        .data
        .add_filter(&filter(FilterMode::Comment, "^nothing"))
        .unwrap();
    harness
        .data
        .add_filter(&filter(FilterMode::Comment, "under.ined"))
        .unwrap();
    let mut other = comment();
    other.body_html = "plain".to_owned();
    let kept = harness
        .data
        .filter_comments(vec![comment(), other, comment()])
        .unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].body_html, "plain");
}

#[tokio::test]
async fn a_comment_filter_may_use_lookaround_and_backreferences() {
    let harness = Harness::start().await;
    harness
        .data
        .add_filter(&filter(FilterMode::Comment, r"(?<=un)d(?=efined)"))
        .unwrap();
    harness
        .data
        .add_filter(&filter(FilterMode::Comment, r"(?<pair>\w)\k<pair>"))
        .unwrap();
    let bodies = ["undefined", "all", "kept", "udefined"];
    let comments = bodies
        .map(|body| {
            let mut next = comment();
            next.body_html = body.to_owned();
            next
        })
        .to_vec();
    let kept = harness.data.filter_comments(comments).unwrap();
    assert_eq!(
        kept.iter()
            .map(|c| c.body_html.as_str())
            .collect::<Vec<_>>(),
        ["kept", "udefined"]
    );
}

#[tokio::test]
async fn an_invalid_expression_is_an_error_only_when_it_is_evaluated() {
    let harness = Harness::start().await;
    harness
        .data
        .add_filter(&filter(FilterMode::Comment, "("))
        .unwrap();
    assert!(matches!(
        harness.data.filter_comments(vec![comment()]),
        Err(Error::Pattern)
    ));
    assert!(harness.data.filter_comments(Vec::new()).unwrap().is_empty());

    let dropped = Harness::with(
        &[("comment_threshold", Value::Integer(0))],
        crate::support::site,
    )
    .await;
    dropped
        .data
        .add_filter(&filter(FilterMode::Comment, "("))
        .unwrap();
    assert!(
        dropped
            .data
            .filter_comments(vec![comment()])
            .unwrap()
            .is_empty()
    );
}
