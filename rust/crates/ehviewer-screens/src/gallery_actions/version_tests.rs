use std::sync::Arc;

use ehviewer_domain::download::DownloadState;

use super::tests::{actions, downloaded, pumped};
use super::{Choice, GalleryActions, Notice, PERMISSION_TAG, Sheet};
use crate::env::{DefaultLabel, Failure, Inherited};
use crate::navigator::Answer;
use crate::testing::{DownloadCall, Host, VersionCall, gallery};

/// Gallery `newer` has an earlier download `earlier` in the default group.
fn earlier_of(host: &Host, newer: i64, earlier: i64) {
    host.versions.inherited.lock().unwrap().insert(
        newer,
        Inherited {
            label: Some(None),
            earlier: Some((earlier, format!("earlier {earlier}"))),
        },
    );
}

/// The label of the earlier download becomes `label`.
fn in_label(host: &Host, newer: i64, label: &str) {
    let mut inherited = host.versions.inherited.lock().unwrap();
    inherited.get_mut(&newer).unwrap().label = Some(Some(label.to_owned()));
}

/// The label of the earlier download is gone.
fn label_gone(host: &Host, newer: i64) {
    let mut inherited = host.versions.inherited.lock().unwrap();
    inherited.get_mut(&newer).unwrap().label = None;
}

fn question(earlier: i64) -> Sheet {
    Sheet::ReplaceEarlier {
        title: format!("earlier {earlier}"),
    }
}

/// A host whose downloads ask for a label: there are labels and no default.
fn labelled() -> Arc<Host> {
    let host = Host::new();
    host.downloads.set_labels(&["a", "b"]);
    host
}

/// Downloads gallery 2, the newer version of the downloaded gallery 1, and
/// takes the start's success.
async fn started(host: &Arc<Host>) -> GalleryActions {
    earlier_of(host, 2, 1);
    let mut actions = actions(host);
    actions.download(vec![gallery(2)]);
    pumped(&mut actions).await;
    actions
}

fn answers(host: &Host) -> Vec<VersionCall> {
    host.versions.calls()
}

#[tokio::test(start_paused = true)]
async fn a_newer_version_takes_the_earlier_label_and_leaves_the_setting() {
    for (label, default) in [
        (Some("b"), DefaultLabel::Ask),
        (Some("b"), DefaultLabel::Label("a".to_owned())),
        (None, DefaultLabel::Label("a".to_owned())),
        (None, DefaultLabel::Ask),
    ] {
        let host = labelled();
        host.downloads
            .configure(|options| options.default_label = default);
        earlier_of(&host, 2, 1);
        if let Some(label) = label {
            in_label(&host, 2, label);
        }
        let mut actions = actions(&host);
        actions.open(gallery(2));
        actions.pick(Choice::Download);
        assert_eq!(actions.view().sheet, None);
        assert_eq!(actions.view().notice, Some(Notice::Added));
        assert_eq!(
            host.downloads.calls(),
            [DownloadCall::Start(2, label.map(str::to_owned))]
        );
    }
}

#[tokio::test(start_paused = true)]
async fn the_question_follows_the_successful_start_and_leaves_the_notice() {
    let host = labelled();
    earlier_of(&host, 2, 1);
    in_label(&host, 2, "a");
    let mut actions = actions(&host);
    actions.download(vec![gallery(2)]);
    assert_eq!(actions.view().sheet, None);
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, Some(question(1)));
    assert_eq!(actions.view().notice, Some(Notice::Added));
}

#[tokio::test(start_paused = true)]
async fn an_earlier_label_that_is_gone_asks_as_usual_and_the_question_still_follows() {
    let host = labelled();
    earlier_of(&host, 2, 1);
    label_gone(&host, 2);
    let mut actions = actions(&host);
    actions.download(vec![gallery(2)]);
    assert!(matches!(
        actions.view().sheet,
        Some(Sheet::DownloadLabel { .. })
    ));
    actions.pick_download_label(2, false);
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, Some(question(1)));
    assert_eq!(
        host.downloads.calls()[0],
        DownloadCall::Start(2, Some("b".to_owned()))
    );
}

#[tokio::test(start_paused = true)]
async fn a_dismissed_label_question_downloads_nothing_and_asks_nothing() {
    let host = labelled();
    earlier_of(&host, 2, 1);
    label_gone(&host, 2);
    let mut actions = actions(&host);
    actions.download(vec![gallery(2)]);
    actions.dismiss();
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(host.downloads.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn without_an_earlier_download_nothing_is_taken_over_or_asked() {
    let host = Host::new();
    let mut actions = actions(&host);
    actions.download(vec![gallery(2)]);
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(host.downloads.calls(), [DownloadCall::Start(2, None)]);
}

#[tokio::test(start_paused = true)]
async fn several_galleries_neither_take_a_label_nor_ask() {
    let host = labelled();
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Label("a".to_owned()));
    earlier_of(&host, 2, 1);
    in_label(&host, 2, "b");
    earlier_of(&host, 4, 3);
    in_label(&host, 4, "b");
    let mut actions = actions(&host);
    actions.download(vec![gallery(2), gallery(4)]);
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(
        host.downloads.calls(),
        [
            DownloadCall::Start(2, Some("a".to_owned())),
            DownloadCall::Start(4, Some("a".to_owned()))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_listed_gallery_resumes_without_asking() {
    let host = labelled();
    downloaded(&host, DownloadState::Finished);
    let mut actions = started(&host).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(host.downloads.calls(), [DownloadCall::Start(2, None)]);
    actions.answer_replacement(true);
    assert_eq!(answers(&host), []);
}

#[tokio::test(start_paused = true)]
async fn a_failed_start_asks_nothing() {
    let host = Host::new();
    *host.downloads.failure.lock().unwrap() = Some(Failure::new("queue"));
    let actions = started(&host).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(
        actions.view().notice,
        Some(Notice::Failed(Failure::new("queue")))
    );
}

#[tokio::test(start_paused = true)]
async fn an_earlier_download_that_left_the_list_during_the_start_is_not_asked_about() {
    let host = Host::new();
    earlier_of(&host, 2, 1);
    let mut actions = actions(&host);
    actions.download(vec![gallery(2)]);
    host.versions.inherited.lock().unwrap().clear();
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, None);
}

#[tokio::test(start_paused = true)]
async fn both_buttons_answer_once_and_a_dismissal_answers_nothing() {
    for delete in [true, false] {
        let host = Host::new();
        let mut actions = started(&host).await;
        actions.answer_replacement(delete);
        assert_eq!(actions.view().sheet, None);
        actions.answer_replacement(!delete);
        assert_eq!(answers(&host), [VersionCall::Answer(1, 2, delete)]);
    }

    let host = Host::new();
    let mut actions = started(&host).await;
    actions.dismiss();
    assert_eq!(actions.view().sheet, None);
    actions.answer_replacement(true);
    assert_eq!(answers(&host), []);
}

#[tokio::test(start_paused = true)]
async fn an_applied_answer_refreshes_the_marks_and_a_failed_one_is_told() {
    let host = Host::new();
    let mut actions = started(&host).await;
    assert!(actions.take_downloads_changed());
    actions.answer_replacement(true);
    pumped(&mut actions).await;
    assert!(actions.take_downloads_changed());
    assert_eq!(actions.view().notice, Some(Notice::Added));

    for delete in [true, false] {
        let host = Host::new();
        let mut actions = started(&host).await;
        *host.versions.failure.lock().unwrap() = Some(Failure::new("disk"));
        actions.answer_replacement(delete);
        pumped(&mut actions).await;
        assert_eq!(
            actions.view().notice,
            Some(Notice::Failed(Failure::new("disk")))
        );
    }
}

#[tokio::test(start_paused = true)]
async fn the_question_waits_while_another_sheet_is_open() {
    let host = Host::new();
    earlier_of(&host, 2, 1);
    let mut actions = actions(&host);
    actions.download(vec![gallery(2)]);
    actions.open(gallery(3));
    pumped(&mut actions).await;
    assert!(matches!(actions.view().sheet, Some(Sheet::Actions { .. })));
    // The answer is for a question that shows.
    actions.answer_replacement(true);
    assert_eq!(answers(&host), []);
    actions.dismiss();
    assert_eq!(actions.view().sheet, Some(question(1)));
}

#[tokio::test(start_paused = true)]
async fn the_question_waits_while_a_favorite_note_loads() {
    let host = Host::new();
    let note = host.details.notes.expect();
    let mut actions = started(&host).await;
    let mut favorite = gallery(3);
    favorite.favorite_slot = 3;
    actions.favorite(favorite);
    assert_eq!(actions.view().sheet, None);
    note.send(Ok(String::new())).unwrap();
    pumped(&mut actions).await;
    assert!(matches!(
        actions.view().sheet,
        Some(Sheet::FavoriteSlot { .. })
    ));
    actions.dismiss();
    assert_eq!(actions.view().sheet, Some(question(1)));
}

#[tokio::test(start_paused = true)]
async fn the_permission_comes_first_and_the_question_waits_for_the_next_one() {
    let host = Host::new();
    let mut actions = started(&host).await;
    *host.downloads.asks_notifications.lock().unwrap() = true;
    actions.download(vec![gallery(3)]);
    assert_eq!(actions.view().sheet, None);
    actions.answered(PERMISSION_TAG, &Answer::Done);
    assert_eq!(actions.view().sheet, Some(question(1)));
}

#[tokio::test(start_paused = true)]
async fn a_second_question_does_not_replace_the_one_that_shows() {
    let host = Host::new();
    let mut actions = started(&host).await;
    earlier_of(&host, 4, 3);
    actions.download(vec![gallery(4)]);
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, Some(question(1)));
    actions.answer_replacement(true);
    assert_eq!(answers(&host), [VersionCall::Answer(1, 2, true)]);
    assert_eq!(actions.view().sheet, None);
}
