use ehviewer_domain::settings::catalog;

use super::StoredRows;
use super::privacy::{Dialog, Notice, PrivacyModel};
use super::rows::{Id, Kind, Summary};
use super::support::{context, find, ids};
use crate::env::Failure;
use crate::navigator::{Answer, Model, Saved};
use crate::testing::{ConfigCall, Host, settle};

fn model(host: &std::sync::Arc<Host>) -> PrivacyModel {
    PrivacyModel::new(&context(host))
}

#[tokio::test(start_paused = true)]
async fn the_lock_rows_follow_the_switch_and_the_platforms_support() {
    let host = Host::new();
    host.effects.set_authentication_supported(false);
    let model = model(&host);
    let rows = model.view().rows;
    assert_eq!(
        ids(&rows),
        [Id::Security, Id::EnabledSecurity, Id::ClearSearchHistory]
    );
    assert!(!find(&rows, Id::Security).enabled);

    host.effects.set_authentication_supported(None);
    assert!(!find(&model.view().rows, Id::Security).enabled);

    host.effects.set_authentication_supported(true);
    host.configuration.put_flag(catalog::SECURITY, true);
    let rows = model.view().rows;
    assert_eq!(
        ids(&rows),
        [
            Id::Security,
            Id::SecurityDelay,
            Id::EnabledSecurity,
            Id::ClearSearchHistory
        ]
    );
    assert!(find(&rows, Id::SecurityDelay).enabled);
    assert_eq!(find(&rows, Id::SecurityDelay).summary, Summary::Immediately);
    host.configuration.put_number(catalog::SECURITY_DELAY, 5);
    assert_eq!(
        find(&model.view().rows, Id::SecurityDelay).summary,
        Summary::Number(5)
    );
    assert_eq!(model.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn the_switches_and_the_delay_are_stored() {
    let host = Host::new();
    let mut model = model(&host);
    model.set_switch(Id::Security, true);
    model.slide(Id::SecurityDelay, 12);
    model.set_switch(Id::EnabledSecurity, true);
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::Flag(catalog::SECURITY.key, true),
            ConfigCall::Number(catalog::SECURITY_DELAY.key, 12),
            ConfigCall::Flag(catalog::ENABLED_SECURITY.key, true),
        ]
    );
    let delay = find(&model.view().rows, Id::SecurityDelay).kind.clone();
    assert!(matches!(delay, Kind::Slider { value: 12, .. }));
    host.configuration.fail("set");
    model.set_switch(Id::Security, false);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn clearing_the_history_asks_then_clears_then_says_so() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::Security);
    model.confirm_clear();
    assert_eq!(host.configuration.calls(), [] as [_; 0]);

    model.tap(Id::ClearSearchHistory);
    assert_eq!(model.view().dialog, Some(Dialog::ConfirmClear));
    model.dismiss();
    assert_eq!(model.view().dialog, None);
    model.tap(Id::ClearSearchHistory);
    model.confirm_clear();
    assert_eq!(model.view().dialog, None);
    settle().await;
    model.answered(0, Answer::Done);
    assert_eq!(model.pump(), [] as [_; 0]);
    assert_eq!(host.configuration.calls(), [ConfigCall::ClearHistory]);
    assert_eq!(model.view().notice, Some(Notice::HistoryCleared));
}

#[tokio::test(start_paused = true)]
async fn a_failed_clear_shows_the_failure_instead() {
    let host = Host::new();
    host.configuration.fail("clear_history");
    let mut model = model(&host);
    model.tap(Id::ClearSearchHistory);
    model.confirm_clear();
    settle().await;
    model.pump();
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::new("clear_history")))
    );
}
