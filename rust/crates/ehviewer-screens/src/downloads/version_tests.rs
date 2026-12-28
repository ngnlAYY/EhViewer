//! The marks of newer versions on the cards and the check of the list shown.

use std::sync::Arc;

use ehviewer_spider::Fatal;

use super::tests::{host, ids, model, pumped};
use super::{DownloadsModel, Notice};
use crate::env::{CheckScope, CheckStep, DownloadEvent, Failure};
use crate::navigator::Model as _;
use crate::search_bar::{Input, Searching as _};
use crate::testing::{Host, VersionCall, download_item, settle};
use crate::version_check::{Outcome, Progress};
use crate::view::Since;

fn marked(model: &DownloadsModel) -> Vec<i64> {
    model
        .cards()
        .iter()
        .filter(|card| card.newer.is_some())
        .map(|card| card.gallery.gallery_id)
        .collect()
}

fn newer(host: &Host, galleries: &[i64]) {
    *host.versions.newer.lock().unwrap() = galleries.iter().copied().collect();
}

fn step(done: usize, total: usize, newer: usize) -> CheckStep {
    CheckStep {
        done,
        total,
        refused: 0,
        newer,
    }
}

fn scope(galleries: &[i64]) -> VersionCall {
    VersionCall::Check(CheckScope::Galleries(
        galleries
            .iter()
            .map(|&gid| {
                (
                    gid,
                    download_item(gid, super::DownloadState::None, None)
                        .gallery
                        .token
                        .clone(),
                )
            })
            .collect(),
    ))
}

#[tokio::test(start_paused = true)]
async fn the_marks_are_read_with_the_list_and_patched_on_resume() {
    let host = host();
    newer(&host, &[2]);
    let mut model = model(&host);
    assert_eq!(marked(&model), [2]);

    let held = model.row_changes().revision();
    newer(&host, &[2, 3]);
    model.on_resume();
    assert_eq!(marked(&model), [2, 3]);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![2]));
}

#[tokio::test(start_paused = true)]
async fn a_card_drawn_again_keeps_its_mark() {
    let host = host();
    newer(&host, &[2]);
    let mut model = model(&host);
    let held = model.row_changes().revision();
    let mut item = download_item(2, super::DownloadState::Downloading, Some("a"));
    item.total = 10;
    item.finished = 3;
    host.downloads.emit(&DownloadEvent::Changed(Arc::new(item)));
    pumped(&mut model).await;
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![1]));
    assert_eq!(marked(&model), [2]);
}

#[tokio::test(start_paused = true)]
async fn the_marks_follow_the_list_a_filter_and_the_search_show() {
    let host = host();
    newer(&host, &[2, 4]);
    let mut model = model(&host);
    model.select_group(Some("b"));
    assert_eq!((ids(&model), marked(&model)), (vec![4], vec![4]));
    model.select_group(Some(""));
    assert_eq!(marked(&model), [2, 4]);
    model.long_press(1);
    model.search_input(Input::Expanded(true));
    assert_eq!(marked(&model), [2, 4]);
}

#[tokio::test(start_paused = true)]
async fn the_check_asks_about_the_shown_list_and_marks_cards_step_by_step() {
    let host = host();
    let steps = host.versions.expect_check();
    let mut model = model(&host);
    model.select_group(Some("a"));
    model.check_versions();
    model.check_versions();
    assert_eq!(model.view().check, None);
    assert_eq!(host.versions.calls(), [scope(&[1, 2])]);

    steps.send(Ok(step(0, 2, 0))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().check, Some(Progress { done: 0, total: 2 }));

    let held = model.row_changes().revision();
    newer(&host, &[2]);
    steps.send(Ok(step(2, 2, 1))).unwrap();
    pumped(&mut model).await;
    assert_eq!(marked(&model), [2]);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![1]));
    assert_eq!(model.view().notice, None);

    drop(steps);
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(view.check, None);
    assert_eq!(
        view.notice,
        Some(Notice::VersionCheck(Outcome::Found {
            newer: 1,
            checked: 2
        }))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_failed_check_is_a_notice_and_a_cancelled_one_says_nothing() {
    let host = host();
    let failing = host.versions.expect_check();
    let cancelled = host.versions.expect_check();
    let mut model = model(&host);
    model.check_versions();
    failing.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::VersionCheck(Outcome::Failed(Failure::new(
            "offline"
        ))))
    );
    model.dismiss_notice();

    model.check_versions();
    cancelled.send(Ok(step(0, 4, 0))).unwrap();
    pumped(&mut model).await;
    model.cancel_version_check();
    assert_eq!(model.view().check, None);
    settle().await;
    assert!(cancelled.is_closed());
    pumped(&mut model).await;
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_check_goes_on_under_another_screen_and_ends_with_its_own() {
    let host = host();
    let steps = host.versions.expect_check();
    let mut model = model(&host);
    model.check_versions();
    model.open_detail(1);
    pumped(&mut model).await;
    model.on_resume();
    steps.send(Ok(step(0, 4, 0))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().check, Some(Progress { done: 0, total: 4 }));
    drop(model);
    settle().await;
    assert!(steps.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_list_that_is_not_read_yet_is_not_checked() {
    let host = host();
    host.downloads.prepare(false);
    let mut model = model(&host);
    model.on_resume();
    model.check_versions();
    assert_eq!(host.versions.calls(), []);
}

#[tokio::test(start_paused = true)]
async fn the_end_of_a_check_keeps_a_fatal_notice_that_was_not_shown() {
    let host = host();
    newer(&host, &[2]);
    let steps = host.versions.expect_check();
    let mut model = model(&host);
    model.check_versions();
    host.downloads
        .emit(&DownloadEvent::Fatal(Fatal::IpBanned("banned".to_owned())));
    pumped(&mut model).await;
    steps.send(Ok(step(2, 2, 1))).unwrap();
    pumped(&mut model).await;
    drop(steps);
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(view.check, None);
    assert_eq!(view.notice, Some(Notice::Fatal(Failure::new("banned"))));
    assert_eq!(marked(&model), [2]);
}
