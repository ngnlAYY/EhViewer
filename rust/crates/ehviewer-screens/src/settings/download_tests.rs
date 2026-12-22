use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::port::Error;
use ehviewer_effects::request::{Permission, Request, Uri};

use super::StoredRows;
use super::download::{Dialog, DownloadModel, Notice};
use super::rows::{Id, Kind, Summary};
use super::support::{context, find, ids, picked};
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::{ConfigCall, Host, settle};

fn model(host: &std::sync::Arc<Host>) -> DownloadModel {
    DownloadModel::new(&context(host))
}

fn platform(request: Request, tag: u64) -> Command {
    Command::Platform { request, tag }
}

async fn settled(model: &mut DownloadModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

#[tokio::test(start_paused = true)]
async fn the_rows_show_the_location_and_the_options() {
    let host = Host::new();
    let model = model(&host);
    let rows = model.view().rows;
    assert_eq!(
        ids(&rows),
        [
            Id::DownloadLocation,
            Id::MediaScan,
            Id::MultiThreadDownload,
            Id::DownloadDelay,
            Id::TimeoutSpeed,
            Id::PreloadImage,
            Id::DownloadOriginImage,
            Id::SaveAsCbz,
            Id::ArchiveMetadata,
        ]
    );
    assert_eq!(
        find(&rows, Id::DownloadLocation).summary,
        Summary::Text("/downloads".to_owned())
    );
    assert_eq!(find(&rows, Id::MediaScan).summary, Summary::State(false));
    assert_eq!(
        find(&rows, Id::MultiThreadDownload).summary,
        Summary::Number(3)
    );
    assert_eq!(
        find(&rows, Id::DownloadDelay).summary,
        Summary::Number(1000)
    );
    assert_eq!(find(&rows, Id::PreloadImage).summary, Summary::Number(5));
    assert!(matches!(
        find(&rows, Id::TimeoutSpeed).kind,
        Kind::Slider {
            min: 3,
            max: 10,
            value: 6,
            shown: 64,
            ..
        }
    ));
    assert_eq!(model.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn the_options_are_stored() {
    let host = Host::new();
    let mut model = model(&host);
    model.set_switch(Id::MediaScan, true);
    model.choose(Id::MultiThreadDownload, 5);
    model.slide(Id::TimeoutSpeed, 8);
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::Flag(catalog::MEDIA_SCAN.key, true),
            ConfigCall::Number(catalog::MULTI_THREAD_DOWNLOAD.key, 5),
            ConfigCall::Number(catalog::TIMEOUT_SPEED.key, 8),
        ]
    );
    assert_eq!(
        find(&model.view().rows, Id::MediaScan).summary,
        Summary::State(true)
    );
    host.configuration.fail("set");
    model.choose(Id::DownloadDelay, 0);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn an_empty_default_directory_opens_the_picker_and_the_tree_becomes_the_location() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::MediaScan);
    model.tap(Id::DownloadLocation);
    assert_eq!(model.pump(), [platform(Request::PickDirectory, 0)]);
    model.answered(0, picked(Some("content://tree/1")));
    assert_eq!(settled(&mut model).await, [] as [_; 0]);
    assert_eq!(
        host.configuration.calls(),
        [ConfigCall::UseTree(Uri::new("content://tree/1"))]
    );
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_dismissed_picker_or_a_tree_that_fails_changes_nothing_or_says_so() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::DownloadLocation);
    model.pump();
    model.answered(0, picked(None));
    assert_eq!(settled(&mut model).await, [] as [_; 0]);
    assert_eq!(host.configuration.calls(), [] as [_; 0]);

    host.configuration.fail("tree");
    model.tap(Id::DownloadLocation);
    model.pump();
    model.answered(0, picked(Some("content://tree/2")));
    settled(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::CannotGetLocation));
    model.answered(0, Answer::Done);
    model.answered(9, picked(None));
}

#[tokio::test(start_paused = true)]
async fn a_default_directory_with_files_warns_and_offers_a_new_location() {
    let host = Host::new();
    host.configuration.clear_result(true, true);
    let mut model = model(&host);
    model.tap(Id::DownloadLocation);
    assert_eq!(model.view().dialog, Some(Dialog::NotEmpty { reset: false }));
    model.choose_new_location();
    assert_eq!(model.view().dialog, None);
    assert_eq!(model.pump(), [platform(Request::PickDirectory, 0)]);
    model.choose_new_location();
    model.cancel_warning();
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_warning_resets_to_the_default_directory_away_from_it() {
    let host = Host::new();
    host.configuration.clear_result(true, false);
    let mut model = model(&host);
    model.tap(Id::DownloadLocation);
    assert_eq!(model.view().dialog, Some(Dialog::NotEmpty { reset: true }));
    model.cancel_warning();
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::ReleasePermissions,
            ConfigCall::UseDefaultDirectory
        ]
    );
    crate::testing::settle().await;
    assert_eq!(model.pump(), [] as [_; 0]);
    model.tap(Id::DownloadLocation);
    model.dismiss();
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn without_a_picker_an_old_platform_asks_for_storage_access() {
    let host = Host::new();
    host.configuration.old_platform();
    let mut model = model(&host);
    model.tap(Id::DownloadLocation);
    model.pump();
    model.answered(0, Answer::Failed(Error::NoHandler));
    assert_eq!(
        model.pump(),
        [platform(
            Request::RequestPermission(Permission::StorageWrite),
            1
        )]
    );
    model.answered(
        1,
        Answer::Event(Event::PermissionAnswered {
            ticket: Ticket::new(1),
            granted: true,
        }),
    );
    settled(&mut model).await;
    assert_eq!(host.configuration.calls(), [ConfigCall::UseAppDirectory]);
    assert_eq!(model.view().notice, None);

    host.configuration.fail("app_directory");
    model.answered(
        1,
        Answer::Event(Event::PermissionAnswered {
            ticket: Ticket::new(1),
            granted: true,
        }),
    );
    settled(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::CannotGetLocation));
}

#[tokio::test(start_paused = true)]
async fn a_newer_platform_or_a_refused_permission_says_the_location_is_unavailable() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::DownloadLocation);
    model.pump();
    model.answered(0, Answer::Failed(Error::Unsupported));
    assert_eq!(model.view().notice, Some(Notice::CannotGetLocation));
    model.dismiss_notice();

    model.answered(
        1,
        Answer::Event(Event::PermissionAnswered {
            ticket: Ticket::new(1),
            granted: false,
        }),
    );
    assert_eq!(model.view().notice, Some(Notice::CannotGetLocation));
    model.dismiss_notice();
    model.answered(1, Answer::Failed(Error::Failed));
    assert_eq!(model.view().notice, Some(Notice::CannotGetLocation));
}
