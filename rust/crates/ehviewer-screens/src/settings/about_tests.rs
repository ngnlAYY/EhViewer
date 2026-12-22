use ehviewer_domain::destination::Destination;
use ehviewer_domain::settings::catalog;
use ehviewer_effects::port::Error;
use ehviewer_effects::request::Request;
use ehviewer_i18n::Str;

use super::StoredRows;
use super::about::{AboutModel, Dialog, Notice};
use super::rows::{Id, Kind, Summary};
use super::support::{context, find, ids};
use crate::env::Failure;
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::{ConfigCall, Host, ScriptedConfiguration, offer, settle};

fn model(host: &std::sync::Arc<Host>) -> AboutModel {
    AboutModel::new(&context(host))
}

async fn settled(model: &mut AboutModel) {
    settle().await;
    model.pump();
}

#[tokio::test(start_paused = true)]
async fn the_rows_show_the_build_and_the_update_options() {
    let host = Host::new();
    let mut model = model(&host);
    let view = model.view();
    assert_eq!(
        ids(&view.rows),
        [
            Id::Declaration,
            Id::Author,
            Id::LatestRelease,
            Id::Source,
            Id::License,
            Id::Version,
            Id::BackupBeforeUpdate,
            Id::CiUpdateChannel,
            Id::AutoUpdates,
            Id::CheckForUpdates,
        ]
    );
    assert_eq!(
        find(&view.rows, Id::Source).kind,
        Kind::Link(Some("https://github.com/owner/name".to_owned()))
    );
    assert_eq!(
        find(&view.rows, Id::LatestRelease).kind,
        Kind::Link(Some("https://github.com/owner/name/releases".to_owned()))
    );
    assert_eq!(
        find(&view.rows, Id::Version).summary,
        Summary::Build(ScriptedConfiguration::build_info())
    );
    assert!(!view.busy);
    assert_eq!(model.saved(), Saved::Blank);

    model.set_switch(Id::BackupBeforeUpdate, true);
    model.choose(Id::AutoUpdates, 30);
    model.tap(Id::License);
    assert_eq!(
        model.pump(),
        [Command::Navigate {
            destination: Destination::Licenses,
            single_top: false
        }]
    );
    model.answered(0, Answer::Done);
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::Flag(catalog::BACKUP_BEFORE_UPDATE.key, true),
            ConfigCall::Number(catalog::UPDATE_INTERVAL_DAYS.key, 30),
        ]
    );
    host.configuration.fail("set");
    model.set_switch(Id::CiUpdateChannel, true);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_links_open_in_the_browser() {
    let host = Host::new();
    let mut model = model(&host);
    model.open_link("https://github.com/owner/name".to_owned());
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Request::OpenUrl("https://github.com/owner/name".to_owned()),
            tag: 0
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_latest_build_says_so() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::CheckForUpdates);
    assert!(model.view().busy);
    assert!(!find(&model.view().rows, Id::CheckForUpdates).enabled);
    model.tap(Id::CheckForUpdates);
    settled(&mut model).await;
    assert_eq!(host.configuration.calls(), [ConfigCall::CheckUpdate(true)]);
    assert_eq!(model.view().notice, Some(Notice::AlreadyLatest));
    assert!(!model.view().busy);
}

#[tokio::test(start_paused = true)]
async fn a_found_release_is_offered_and_installed_after_the_backup_the_setting_asks_for() {
    let host = Host::new();
    host.configuration.offer_release();
    host.configuration
        .put_flag(catalog::BACKUP_BEFORE_UPDATE, true);
    let mut model = model(&host);
    model.tap(Id::CheckForUpdates);
    settled(&mut model).await;
    assert_eq!(model.view().dialog, Some(Dialog::NewVersion(offer())));
    model.confirm_update();
    assert!(model.view().busy);
    settled(&mut model).await;
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::CheckUpdate(true),
            ConfigCall::BackupDatabase,
            ConfigCall::Download(offer()),
            ConfigCall::Install,
        ]
    );
    assert_eq!(model.view().notice, None);
    assert!(!model.view().busy);
    model.confirm_update();
    assert_eq!(host.configuration.calls().len(), 4);
}

#[tokio::test(start_paused = true)]
async fn a_dismissed_offer_ends_quietly_and_a_failed_step_shows_its_failure() {
    let host = Host::new();
    host.configuration.offer_release();
    let mut model = model(&host);
    model.tap(Id::CheckForUpdates);
    settled(&mut model).await;
    model.dismiss();
    assert_eq!(model.view().dialog, None);
    assert_eq!(model.view().notice, None);

    model.tap(Id::CheckForUpdates);
    settled(&mut model).await;
    host.configuration.fail("download");
    model.confirm_update();
    settled(&mut model).await;
    assert_eq!(
        host.configuration.calls().last(),
        Some(&ConfigCall::Download(offer()))
    );
    assert_eq!(
        model.view().notice,
        Some(Notice::UpdateFailed(Failure::new("download")))
    );
    model.dismiss_notice();

    host.configuration.fail("check");
    model.tap(Id::CheckForUpdates);
    settled(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::UpdateFailed(Failure::new("check")))
    );
}

#[tokio::test(start_paused = true)]
async fn a_link_without_a_browser_says_so() {
    let host = Host::new();
    let mut model = model(&host);
    model.open_link("https://github.com/owner/name".to_owned());
    model.answered(0, Answer::Failed(Error::NoHandler));
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::keyed(Str::NoBrowserInstalled)))
    );
}
