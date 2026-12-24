//! The marks of newer versions on the local favorites and their check.

use std::sync::Arc;

use ehviewer_screen_rules::favorites::Category;

use super::tests::{cloud, host, local, pumped};
use super::{FabAction, FavoritesModel, Notice};
use crate::env::{CheckScope, CheckStep, Failure};
use crate::navigator::Model as _;
use crate::testing::{Host, VersionCall, cloud_page, settle};
use crate::version_check::{Outcome, Progress};
use crate::view::Since;

fn marked(model: &FavoritesModel) -> Vec<i64> {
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
    let host = host();
    newer(&host, &[2, 30]);
    let mut model = local(&host).await;
    assert_eq!(marked(&model), [2]);
    model.item_shown(19);
    pumped(&mut model).await;
    assert_eq!(marked(&model), [2, 30]);

    let held = model.row_changes().revision();
    newer(&host, &[30]);
    model.on_resume();
    assert_eq!(marked(&model), [30]);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![1]));
}

#[tokio::test(start_paused = true)]
async fn cloud_favorites_show_no_mark_and_offer_no_check() {
    let host = host();
    newer(&host, &[1, 2]);
    let mut model = cloud(&host, 0).await;
    assert_eq!(model.rows().len(), 3);
    assert_eq!(marked(&model), [] as [i64; 0]);
    assert!(!model.view().fab.actions.contains(&FabAction::CheckVersions));
    model.fab_tapped(FabAction::CheckVersions);
    assert_eq!(host.versions.calls(), []);
}

#[tokio::test(start_paused = true)]
async fn the_check_covers_every_local_favorite_and_marks_rows_step_by_step() {
    let host = host();
    let steps = host.versions.expect_check();
    let mut model = local(&host).await;
    assert_eq!(
        model.view().fab.actions.last(),
        Some(&FabAction::CheckVersions)
    );
    model.toggle_menu(true);
    model.fab_tapped(FabAction::CheckVersions);
    assert!(!model.view().fab.expanded);
    model.fab_tapped(FabAction::CheckVersions);
    assert_eq!(
        host.versions.calls(),
        [VersionCall::Check(CheckScope::LocalFavorites)]
    );

    steps.send(Ok(step(0, 45, 0))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().check, Some(Progress { done: 0, total: 45 }));
    let held = model.row_changes().revision();
    newer(&host, &[3]);
    steps.send(Ok(step(45, 45, 4))).unwrap();
    pumped(&mut model).await;
    assert_eq!(marked(&model), [3]);
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![2]));

    drop(steps);
    pumped(&mut model).await;
    assert_eq!(model.view().check, None);
    assert_eq!(
        model.view().notice,
        Some(Notice::VersionCheck(Outcome::Found {
            newer: 4,
            checked: 45
        }))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_selection_offers_no_check() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(1);
    model.fab_tapped(FabAction::CheckVersions);
    assert_eq!(host.versions.calls(), []);
    assert!(model.is_selected(1));
}

#[tokio::test(start_paused = true)]
async fn a_check_goes_on_over_a_cloud_category_which_takes_no_mark_from_it() {
    let host = host();
    let steps = host.versions.expect_check();
    let mut model = local(&host).await;
    model.fab_tapped(FabAction::CheckVersions);
    steps.send(Ok(step(0, 45, 0))).unwrap();
    pumped(&mut model).await;

    newer(&host, &[1, 2]);
    let answer = host.favorites.cloud.expect();
    model.pick_category(Category::Cloud(0));
    answer.send(Ok(cloud_page(1..4, None, None))).unwrap();
    pumped(&mut model).await;
    steps.send(Ok(step(45, 45, 2))).unwrap();
    pumped(&mut model).await;
    assert_eq!(marked(&model), [] as [i64; 0]);
    assert_eq!(
        model.view().check,
        Some(Progress {
            done: 45,
            total: 45
        })
    );

    model.pick_category(Category::Local);
    pumped(&mut model).await;
    assert_eq!(marked(&model), [1, 2]);
    model.cancel_version_check();
    assert_eq!(model.view().check, None);
    settle().await;
    assert!(steps.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_failed_check_is_a_notice() {
    let host = host();
    let steps = host.versions.expect_check();
    let mut model = local(&host).await;
    model.fab_tapped(FabAction::CheckVersions);
    steps.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::VersionCheck(Outcome::Failed(Failure::new(
            "offline"
        ))))
    );
}
