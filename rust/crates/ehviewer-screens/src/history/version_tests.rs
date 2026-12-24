//! The marks of newer versions on the rows and the check of the history.

use std::sync::Arc;

use super::tests::{host, model, pumped};
use super::{HistoryModel, Notice};
use crate::env::{CheckScope, CheckStep, Failure};
use crate::navigator::Model as _;
use crate::testing::{Host, VersionCall, settle};
use crate::version_check::{Outcome, Progress};
use crate::view::Since;

fn marked(model: &HistoryModel) -> Vec<i64> {
    model
        .rows()
        .iter()
        .map(|row| row.gallery.gallery_id)
        .filter(|&gid| model.has_newer(gid))
        .collect()
}

fn newer(host: &Arc<Host>, galleries: &[i64]) {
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

#[tokio::test(start_paused = true)]
async fn the_marks_are_read_with_each_page_and_patched_on_resume() {
    let host = host(1..=100);
    newer(&host, &[2, 70]);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(marked(&model), [2]);
    model.row_shown(59);
    pumped(&mut model).await;
    assert_eq!(marked(&model), [2, 70]);

    let held = model.row_changes().revision();
    newer(&host, &[70]);
    model.on_resume();
    assert_eq!(marked(&model), [70]);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![1]));
}

#[tokio::test(start_paused = true)]
async fn the_check_covers_the_whole_history_and_marks_rows_step_by_step() {
    let host = host(1..=3);
    let steps = host.versions.expect_check();
    let mut model = model(&host);
    pumped(&mut model).await;
    model.check_versions();
    model.check_versions();
    assert_eq!(
        host.versions.calls(),
        [VersionCall::Check(CheckScope::History)]
    );

    steps.send(Ok(step(0, 200, 0))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().check,
        Some(Progress {
            done: 0,
            total: 200
        })
    );
    let held = model.row_changes().revision();
    newer(&host, &[3]);
    steps.send(Ok(step(200, 200, 9))).unwrap();
    pumped(&mut model).await;
    assert_eq!(marked(&model), [3]);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![2]));

    drop(steps);
    pumped(&mut model).await;
    assert_eq!(model.view().check, None);
    assert_eq!(
        model.view().notice,
        Some(Notice::VersionCheck(Outcome::Found {
            newer: 9,
            checked: 200
        }))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_failed_check_is_a_notice_and_a_cancelled_one_is_aborted() {
    let host = host(1..=3);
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

    model.check_versions();
    settle().await;
    model.cancel_version_check();
    settle().await;
    assert!(cancelled.is_closed());
    assert_eq!(model.view().check, None);
}
