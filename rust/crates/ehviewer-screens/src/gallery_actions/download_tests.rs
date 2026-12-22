use ehviewer_effects::request::{Permission, Request};

use super::tests::{actions, downloaded, pumped};
use super::{Choice, Notice, PERMISSION_TAG, Sheet};
use crate::env::{DefaultLabel, Failure};
use crate::navigator::{Answer, Command};
use crate::testing::{DownloadCall as Call, Host, gallery};
use ehviewer_domain::download::DownloadState;

fn labels(names: &[&str]) -> Sheet {
    Sheet::DownloadLabel {
        labels: names.iter().map(|name| (*name).to_owned()).collect(),
    }
}

#[tokio::test(start_paused = true)]
async fn a_new_download_asks_for_a_label_and_remembers_the_pick() {
    let host = Host::new();
    host.downloads.set_labels(&["a", "b"]);
    let mut actions = actions(&host);
    actions.pick_download_label(0, false);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(actions.view().sheet, Some(labels(&["a", "b"])));
    assert_eq!(actions.view().notice, None);
    actions.pick_download_label(3, true);
    assert!(actions.view().sheet.is_some());
    actions.pick_download_label(2, true);
    assert_eq!(actions.view().sheet, None);
    assert_eq!(actions.view().notice, Some(Notice::Added));
    assert_eq!(
        host.downloads.calls(),
        [
            Call::Start(1, Some("b".to_owned())),
            Call::Default(DefaultLabel::Label("b".to_owned()))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn the_default_group_pick_is_remembered_as_ungrouped_and_a_plain_pick_forgets_the_default() {
    let host = Host::new();
    host.downloads.set_labels(&["a"]);
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    actions.pick_download_label(0, true);
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Ask);
    actions.open(gallery(2));
    actions.pick(Choice::Download);
    actions.pick_download_label(1, false);
    assert_eq!(
        host.downloads.calls(),
        [
            Call::Start(1, None),
            Call::Default(DefaultLabel::Ungrouped),
            Call::Start(2, Some("a".to_owned())),
            Call::Default(DefaultLabel::Ask)
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_usable_default_label_starts_without_asking() {
    let host = Host::new();
    host.downloads.set_labels(&["a"]);
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Label("a".to_owned()));
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(actions.view().sheet, None);
    assert_eq!(actions.view().notice, Some(Notice::Added));

    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Ungrouped);
    actions.open(gallery(2));
    actions.pick(Choice::Download);
    assert_eq!(
        host.downloads.calls(),
        [Call::Start(1, Some("a".to_owned())), Call::Start(2, None)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_deleted_default_label_asks_and_no_labels_start_unlabelled() {
    let host = Host::new();
    host.downloads.set_labels(&["a"]);
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Label("gone".to_owned()));
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(actions.view().sheet, Some(labels(&["a"])));
    actions.dismiss();

    host.downloads.set_labels(&[]);
    host.downloads
        .configure(|options| options.default_label = DefaultLabel::Ask);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(actions.view().sheet, None);
    assert_eq!(host.downloads.calls(), [Call::Start(1, None)]);
}

#[tokio::test(start_paused = true)]
async fn a_listed_download_resumes() {
    let host = Host::new();
    downloaded(&host, DownloadState::Invalid);
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(host.downloads.calls(), [Call::Start(1, None)]);
    assert_eq!(actions.view().notice, Some(Notice::Added));
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::Added));
}

#[tokio::test(start_paused = true)]
async fn the_notification_permission_is_asked_first_and_any_answer_goes_on() {
    let host = Host::new();
    *host.downloads.asks_notifications.lock().unwrap() = true;
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(
        actions.pump(),
        [Command::Platform {
            request: Request::RequestPermission(Permission::Notifications),
            tag: PERMISSION_TAG
        }]
    );
    assert_eq!(host.downloads.calls(), [] as [_; 0]);
    assert!(!actions.answered(PERMISSION_TAG - 1, &Answer::Done));
    assert!(actions.answered(PERMISSION_TAG, &Answer::Done));
    assert!(!actions.answered(PERMISSION_TAG, &Answer::Done));
    assert_eq!(host.downloads.calls(), [Call::Start(1, None)]);
    assert_eq!(actions.view().notice, Some(Notice::Added));
}

#[tokio::test(start_paused = true)]
async fn a_failed_start_replaces_the_notice_with_the_failure() {
    let host = Host::new();
    *host.downloads.failure.lock().unwrap() = Some(Failure::new("queue"));
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Download);
    assert_eq!(actions.view().notice, Some(Notice::Added));
    pumped(&mut actions).await;
    assert_eq!(
        actions.view().notice,
        Some(Notice::Failed(Failure::new("queue")))
    );
}

#[tokio::test(start_paused = true)]
async fn several_downloads_start_one_after_the_other() {
    let host = Host::new();
    let (first, held) = tokio::sync::oneshot::channel();
    *host.downloads.held.lock().unwrap() = Some(held);
    let mut actions = actions(&host);
    actions.download(vec![gallery(1), gallery(2)]);
    pumped(&mut actions).await;
    assert_eq!(*host.downloads.completed.lock().unwrap(), [] as [_; 0]);
    first.send(()).unwrap();
    pumped(&mut actions).await;
    assert_eq!(
        *host.downloads.completed.lock().unwrap(),
        [Call::Start(1, None), Call::Start(2, None)]
    );
}
