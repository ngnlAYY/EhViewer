//! The pills of the cards, their judging, the quiet check and the update
//! dialog.

use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::{Depth, FullReason, Reuse};
use ehviewer_effects::request::Request;

use super::tests::{host, model, pumped};
use super::{Dialog, DownloadsModel, Notice, Pill};
use crate::env::{
    CheckScope, CheckStep, DefaultLabel, DownloadEvent, Failure, Inherited, JudgeError,
};
use crate::gallery_actions::{self, PERMISSION_TAG, Sheet};
use crate::gallery_update::State;
use crate::navigator::{Answer, Model as _};
use crate::testing::{DownloadCall, Host, VersionCall, download_item, gallery, settle};
use crate::version_check::{Outcome, Progress};

fn marked(host: &Host, galleries: &[i64]) {
    *host.versions.newer.lock().unwrap() = galleries.iter().copied().collect();
}

fn pills(model: &DownloadsModel) -> Vec<(i64, Pill)> {
    model
        .cards()
        .iter()
        .filter_map(|card| Some((card.gallery.gallery_id, card.newer?)))
        .collect()
}

fn judged(host: &Host) -> Vec<i64> {
    host.versions
        .asked()
        .iter()
        .map(|asked| asked.newer)
        .collect()
}

const fn incremental(exact: bool) -> Reuse {
    Reuse::Incremental {
        shared: 3,
        pages: 10,
        exact,
    }
}

const FULL: Reuse = Reuse::Full {
    pages: 10,
    reason: FullReason::NothingShared,
};

fn emit_item(host: &Host, gid: i64, state: DownloadState) {
    let item = download_item(gid, state, None);
    let kept = item.clone();
    host.downloads.edit(|items| {
        items.retain(|item| item.gid() != gid);
        items.push(kept);
    });
    host.downloads.emit(&DownloadEvent::Changed(Arc::new(item)));
}

fn remove_item(host: &Host, gid: i64) {
    let item = download_item(gid, DownloadState::None, None);
    host.downloads
        .edit(|items| items.retain(|item| item.gid() != gid));
    host.downloads.emit(&DownloadEvent::Removed(Arc::new(item)));
}

#[tokio::test(start_paused = true)]
async fn the_marked_cards_are_judged_one_after_the_other() {
    let host = host();
    marked(&host, &[1, 2, 3]);
    let first = host.versions.expect_judgement();
    let second = host.versions.expect_judgement();
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(judged(&host), [101]);
    assert_eq!(host.versions.asked()[0].depth, Depth::Quick);
    assert_eq!(
        pills(&model),
        [
            (1, Pill::Available),
            (2, Pill::Available),
            (3, Pill::Available)
        ]
    );

    first.send(Ok(incremental(false))).unwrap();
    pumped(&mut model).await;
    // The running download waits until it has stopped.
    assert_eq!(judged(&host), [101, 103]);
    second.send(Ok(FULL)).unwrap();
    pumped(&mut model).await;
    assert_eq!(judged(&host), [101, 103]);
    assert_eq!(
        pills(&model),
        [
            (1, Pill::Incremental),
            (2, Pill::Available),
            (3, Pill::Full)
        ]
    );

    emit_item(&host, 2, DownloadState::Finished);
    pumped(&mut model).await;
    assert_eq!(judged(&host), [101, 103, 102]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_judgement_is_not_tried_again() {
    let host = host();
    marked(&host, &[1]);
    let answer = host.versions.expect_judgement();
    let mut model = model(&host);
    answer
        .send(Err(JudgeError::Gallery(Failure::new("gone"))))
        .unwrap();
    pumped(&mut model).await;
    model.on_resume();
    pumped(&mut model).await;
    assert_eq!(judged(&host), [101]);
    assert_eq!(pills(&model), [(1, Pill::Available)]);
}

#[tokio::test(start_paused = true)]
async fn a_failure_of_the_site_stops_judging_the_other_cards() {
    let host = host();
    marked(&host, &[1, 3, 4]);
    let gone = host.versions.expect_judgement();
    let refused = host.versions.expect_judgement();
    let mut model = model(&host);
    // What one gallery meets leaves the others to be judged.
    gone.send(Err(JudgeError::Gallery(Failure::new("gone"))))
        .unwrap();
    pumped(&mut model).await;
    refused
        .send(Err(JudgeError::Site(Failure::new("banned"))))
        .unwrap();
    pumped(&mut model).await;
    model.on_resume();
    pumped(&mut model).await;
    assert_eq!(judged(&host), [101, 103]);
    assert_eq!(
        pills(&model),
        [
            (1, Pill::Available),
            (3, Pill::Available),
            (4, Pill::Available)
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_run_the_filter_hides_takes_the_verdict_away() {
    let host = host();
    marked(&host, &[3]);
    let first = host.versions.expect_judgement();
    let mut model = model(&host);
    model.choose_state();
    let Some(Dialog::State { states, .. }) = model.view().dialog else {
        panic!("no state dialog");
    };
    let idle = states
        .iter()
        .position(|state| *state == Some(DownloadState::None))
        .unwrap();
    model.state_picked(idle);
    first.send(Ok(FULL)).unwrap();
    pumped(&mut model).await;
    assert_eq!(pills(&model), [(3, Pill::Full)]);

    emit_item(&host, 3, DownloadState::Downloading);
    pumped(&mut model).await;
    assert_eq!(pills(&model), []);
    emit_item(&host, 3, DownloadState::None);
    pumped(&mut model).await;
    assert_eq!(pills(&model), [(3, Pill::Available)]);
    assert_eq!(judged(&host), [103, 103]);
}

#[tokio::test(start_paused = true)]
async fn a_newer_version_among_the_downloads_takes_the_pill_and_the_judgement() {
    let host = host();
    marked(&host, &[1]);
    let mut model = model(&host);
    pumped(&mut model).await;
    emit_item(&host, 101, DownloadState::Waiting);
    pumped(&mut model).await;
    settle().await;
    assert_eq!(pills(&model), []);
    assert_eq!(*host.versions.ended.lock().unwrap(), [101]);

    remove_item(&host, 101);
    pumped(&mut model).await;
    assert_eq!(pills(&model), [(1, Pill::Available)]);
    assert_eq!(judged(&host), [101, 101]);
}

#[tokio::test(start_paused = true)]
async fn a_newest_version_that_changes_is_judged_again() {
    let host = host();
    marked(&host, &[1]);
    let answer = host.versions.expect_judgement();
    let mut model = model(&host);
    answer.send(Ok(incremental(false))).unwrap();
    pumped(&mut model).await;
    assert_eq!(pills(&model), [(1, Pill::Incremental)]);
    host.versions.newest.lock().unwrap().insert(1, 201);
    model.on_resume();
    pumped(&mut model).await;
    assert_eq!(pills(&model), [(1, Pill::Available)]);
    assert_eq!(judged(&host), [101, 201]);
}

#[tokio::test(start_paused = true)]
async fn leaving_the_screen_stops_the_judgement_and_the_grid_judges_nothing() {
    let host = host();
    marked(&host, &[1]);
    host.downloads.configure(|options| options.grid = true);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(judged(&host), [] as [i64; 0]);
    model.toggle_grid();
    pumped(&mut model).await;
    assert_eq!(judged(&host), [101]);
    drop(model);
    settle().await;
    assert_eq!(*host.versions.ended.lock().unwrap(), [101]);
}

#[tokio::test(start_paused = true)]
async fn a_due_check_runs_quietly_over_every_download() {
    let host = host();
    *host.versions.due.lock().unwrap() = true;
    let steps = host.versions.expect_check();
    let mut model = model(&host);
    let all = [1, 2, 3, 4].map(|gid| (gid, gallery(gid).token)).to_vec();
    assert_eq!(
        host.versions.calls(),
        [VersionCall::Check(CheckScope::Galleries(all))]
    );
    steps
        .send(Ok(CheckStep {
            done: 4,
            total: 4,
            refused: 0,
            newer: 1,
        }))
        .unwrap();
    marked(&host, &[1]);
    pumped(&mut model).await;
    assert_eq!(model.view().check, None);
    assert_eq!(pills(&model), [(1, Pill::Available)]);
    drop(steps);
    pumped(&mut model).await;
    assert_eq!(model.view().notice, None);
    assert_eq!(
        host.versions.calls().last(),
        Some(&VersionCall::CheckedAutomatically)
    );
}

#[tokio::test(start_paused = true)]
async fn the_menus_check_during_a_quiet_one_shows_it() {
    let host = host();
    *host.versions.due.lock().unwrap() = true;
    let steps = host.versions.expect_check();
    let mut model = model(&host);
    steps
        .send(Ok(CheckStep {
            done: 0,
            total: 4,
            refused: 0,
            newer: 0,
        }))
        .unwrap();
    pumped(&mut model).await;
    model.check_versions();
    assert_eq!(model.view().check, Some(Progress { done: 0, total: 4 }));
    steps.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::VersionCheck(Outcome::Failed(Failure::new(
            "offline"
        ))))
    );
    // A check that failed is due again.
    assert_eq!(host.versions.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_check_that_is_not_due_does_not_run_and_a_due_one_waits_for_the_list() {
    let host = host();
    let _ = model(&host);
    assert_eq!(host.versions.calls(), []);

    *host.versions.due.lock().unwrap() = true;
    host.downloads.prepare(false);
    let _steps = host.versions.expect_check();
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(host.versions.calls(), []);
    host.downloads.prepare(true);
    pumped(&mut model).await;
    assert_eq!(host.versions.calls().len(), 1);
}

fn update_state(model: &DownloadsModel) -> Option<State> {
    model.view().update.map(|view| view.state)
}

/// A model whose dialog for the download 1 offers gallery 101 with a verdict.
async fn offered(host: &Arc<Host>) -> DownloadsModel {
    marked(host, &[1]);
    // The grid judges no card, so the dialog's judgement is the only one.
    host.downloads.configure(|options| options.grid = true);
    let summary = host.versions.expect_summary();
    let judgement = host.versions.expect_judgement();
    let mut model = model(host);
    model.open_update(1);
    assert_eq!(update_state(&model), Some(State::Checking));
    summary.send(Ok(gallery(101))).unwrap();
    judgement.send(Ok(incremental(true))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        update_state(&model),
        Some(State::Offered(Ok(incremental(true))))
    );
    model
}

fn answers(host: &Host) -> Vec<VersionCall> {
    host.versions
        .calls()
        .into_iter()
        .filter(|call| {
            matches!(
                call,
                VersionCall::Follow(..) | VersionCall::Remember(_) | VersionCall::Answer(..)
            )
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn confirming_starts_the_newer_version_and_then_stores_the_answer() {
    let host = host();
    *host.versions.delete_earlier.lock().unwrap() = true;
    host.versions.inherited.lock().unwrap().insert(
        101,
        Inherited {
            label: Some(Some("a".to_owned())),
            earlier: Some((1, "earlier".to_owned())),
        },
    );
    let mut model = offered(&host).await;
    assert_eq!(host.versions.asked()[0].depth, Depth::Exact);
    assert_eq!(host.versions.asked()[0].pages, Some(10));
    assert_eq!(model.view().update.map(|view| view.delete), Some(true));
    let (release, held) = tokio::sync::oneshot::channel();
    *host.downloads.held.lock().unwrap() = Some(held);
    model.gallery_update().unwrap().confirm();
    settle().await;
    assert_eq!(update_state(&model), None);
    assert_eq!(
        host.downloads.calls().last(),
        Some(&DownloadCall::Start(101, Some("a".to_owned())))
    );
    // No wish before the download has started.
    assert_eq!(
        answers(&host),
        [VersionCall::Follow(1, 101), VersionCall::Remember(true)]
    );
    release.send(()).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        answers(&host).last(),
        Some(&VersionCall::Answer(1, 101, true))
    );
    let actions = model.view().actions;
    assert_eq!(actions.sheet, None);
    assert_eq!(actions.notice, Some(gallery_actions::Notice::Added));
}

#[tokio::test(start_paused = true)]
async fn a_start_that_fails_stores_no_answer() {
    let host = host();
    let mut model = offered(&host).await;
    host.versions.inherited.lock().unwrap().insert(
        101,
        Inherited {
            label: Some(None),
            earlier: Some((1, "earlier".to_owned())),
        },
    );
    *host.downloads.failure.lock().unwrap() = Some(Failure::new("full"));
    model.gallery_update().unwrap().set_delete(true);
    model.gallery_update().unwrap().confirm();
    pumped(&mut model).await;
    assert_eq!(
        answers(&host),
        [VersionCall::Follow(1, 101), VersionCall::Remember(true)]
    );
    assert_eq!(
        model.view().actions.notice,
        Some(gallery_actions::Notice::Failed(Failure::new("full")))
    );
}

#[tokio::test(start_paused = true)]
async fn a_dismissed_label_question_stores_no_answer() {
    let host = host();
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Ask);
    let mut model = offered(&host).await;
    model.gallery_update().unwrap().confirm();
    pumped(&mut model).await;
    assert!(matches!(
        model.view().actions.sheet,
        Some(Sheet::DownloadLabel { .. })
    ));
    model.actions().unwrap().dismiss();
    pumped(&mut model).await;
    assert!(
        !host
            .downloads
            .calls()
            .iter()
            .any(|call| matches!(call, DownloadCall::Start(..)))
    );
    assert!(
        !answers(&host)
            .iter()
            .any(|call| matches!(call, VersionCall::Answer(..)))
    );
}

#[tokio::test(start_paused = true)]
async fn the_answer_waits_through_the_permission_request() {
    let host = host();
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Ungrouped);
    *host.downloads.asks_notifications.lock().unwrap() = true;
    let mut model = offered(&host).await;
    model.gallery_update().unwrap().confirm();
    let commands = pumped(&mut model).await;
    assert!(matches!(
        commands.as_slice(),
        [crate::navigator::Command::Platform {
            request: Request::RequestPermission(_),
            tag: PERMISSION_TAG
        }]
    ));
    assert!(
        !host
            .downloads
            .calls()
            .iter()
            .any(|call| matches!(call, DownloadCall::Start(..)))
    );
    model.answered(
        PERMISSION_TAG,
        // The download goes on whatever the answer is.
        Answer::Failed(ehviewer_effects::port::Error::NoHandler),
    );
    pumped(&mut model).await;
    assert_eq!(
        answers(&host).last(),
        Some(&VersionCall::Answer(1, 101, false))
    );
}

#[tokio::test(start_paused = true)]
async fn an_open_dialog_is_not_opened_again_and_cancelling_stops_it() {
    let host = host();
    marked(&host, &[1, 3]);
    host.downloads.configure(|options| options.grid = true);
    let summary = host.versions.expect_summary();
    let mut model = model(&host);
    model.open_update(1);
    model.open_update(1);
    model.open_update(3);
    settle().await;
    assert_eq!(host.versions.calls(), [VersionCall::Summary(101)]);
    summary.send(Ok(gallery(101))).unwrap();
    pumped(&mut model).await;
    // Nothing is offered yet, so confirming does nothing.
    model.gallery_update().unwrap().confirm();
    assert_eq!(update_state(&model), Some(State::Checking));
    model.gallery_update().unwrap().dismiss();
    settle().await;
    assert_eq!(update_state(&model), None);
    assert_eq!(*host.versions.ended.lock().unwrap(), [101]);
}

#[tokio::test(start_paused = true)]
async fn an_unreadable_gallery_offers_nothing_and_a_failed_judgement_still_does() {
    let host = host();
    marked(&host, &[1]);
    host.downloads.configure(|options| options.grid = true);
    let summary = host.versions.expect_summary();
    let mut model = model(&host);
    model.open_update(1);
    summary.send(Err(Failure::new("gone"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        update_state(&model),
        Some(State::Failed(Failure::new("gone")))
    );
    model.gallery_update().unwrap().confirm();
    assert_eq!(answers(&host), []);
    model.gallery_update().unwrap().dismiss();

    let summary = host.versions.expect_summary();
    let judgement = host.versions.expect_judgement();
    model.open_update(1);
    summary.send(Ok(gallery(101))).unwrap();
    judgement
        .send(Err(JudgeError::Site(Failure::new("offline"))))
        .unwrap();
    pumped(&mut model).await;
    assert_eq!(
        update_state(&model),
        Some(State::Offered(Err(Failure::new("offline"))))
    );
    model.gallery_update().unwrap().confirm();
    assert_eq!(answers(&host)[0], VersionCall::Follow(1, 101));
}

#[tokio::test(start_paused = true)]
async fn the_dialog_needs_a_pill_outside_a_selection_and_goes_with_its_download() {
    let host = host();
    marked(&host, &[1]);
    host.downloads.configure(|options| options.grid = false);
    let mut model = model(&host);
    model.open_update(3);
    model.long_press(3);
    model.open_update(1);
    assert_eq!(update_state(&model), None);
    model.long_press(3);
    model.toggle_menu(false);
    model.open_update(1);
    assert_eq!(update_state(&model), Some(State::Checking));
    remove_item(&host, 1);
    pumped(&mut model).await;
    assert_eq!(update_state(&model), None);
}
