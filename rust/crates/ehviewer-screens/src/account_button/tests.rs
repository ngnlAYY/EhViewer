use std::sync::Arc;

use ehviewer_screen_rules::image_limits::{Funds, Limits, Summary};
use ehviewer_screen_rules::shell::destination::Destination;

use super::{AccountButton, Answer, Dialog};
use crate::env::{Failure, Usage};
use crate::navigator::{Command, Context, EntryId};
use crate::testing::{Call, Host, settle};
use crate::view::Changes;

fn button(host: &Arc<Host>) -> AccountButton {
    AccountButton::new(&Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    })
}

fn usage(maximum: i32) -> Usage {
    Usage {
        limits: Limits {
            current: 120,
            maximum,
            reset_cost: 40,
        },
        funds: Funds {
            gp: 1_200,
            credit: 30,
        },
    }
}

async fn pumped(button: &mut AccountButton) -> Vec<Command> {
    settle().await;
    button.pump()
}

#[tokio::test(start_paused = true)]
async fn a_guest_sees_no_avatar_and_a_signed_in_account_sees_its_own() {
    let host = Host::new();
    *host.account.avatar.lock().unwrap() = Some("https://avatars.test/a.png".to_owned());
    let button = button(&host);
    let guest = button.view();
    assert!(!guest.signed_in);
    assert_eq!(guest.avatar, None);
    assert_eq!(guest.dialog, None);
    assert_eq!(guest.answer, Answer::Loading);

    host.configuration.sign_in(false);
    let view = button.view();
    assert!(view.signed_in);
    assert_eq!(view.avatar.as_deref(), Some("https://avatars.test/a.png"));
}

#[tokio::test(start_paused = true)]
async fn a_tap_opens_the_dialog_on_a_spinner_and_the_loaded_limits_replace_it() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let load = host.account.limits.expect();
    let mut button = button(&host);

    button.tapped();
    assert_eq!(button.view().dialog, Some(Dialog::Limits));
    assert_eq!(button.view().answer, Answer::Loading);
    assert!(button.view().refreshing);
    load.send(Ok(usage(5_000))).unwrap();
    assert_eq!(pumped(&mut button).await, [] as [_; 0]);
    assert!(!button.view().refreshing);

    let Answer::Loaded(view) = button.view().answer else {
        panic!("the limits loaded");
    };
    assert!(view.meter);
    assert_eq!(view.summary, Summary::Count);
    assert_eq!((view.current, view.maximum), (120, 5_000));
    assert_eq!(
        (view.gp, view.credit, view.reset_cost),
        (1_200, 30, Some(40))
    );
}

#[tokio::test(start_paused = true)]
async fn restricted_and_normal_limits_have_no_meter() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let mut button = button(&host);
    for (maximum, summary) in [(-1, Summary::Restricted), (0, Summary::Normal)] {
        host.account
            .limits
            .expect()
            .send(Ok(usage(maximum)))
            .unwrap();
        button.tapped();
        pumped(&mut button).await;
        let Answer::Loaded(view) = button.view().answer else {
            panic!("the limits loaded");
        };
        assert!(!view.meter);
        assert_eq!(view.summary, summary);
    }
}

#[tokio::test(start_paused = true)]
async fn a_failed_load_shows_its_text_and_the_next_tap_drops_it() {
    let host = Host::new();
    host.configuration.sign_in(false);
    host.account
        .limits
        .expect()
        .send(Err(Failure::new("offline")))
        .unwrap();
    let mut button = button(&host);

    button.tapped();
    assert!(button.view().refreshing);
    pumped(&mut button).await;
    assert!(!button.view().refreshing);
    assert_eq!(
        button.view().answer,
        Answer::Failed(Failure::new("offline"))
    );

    let again = host.account.limits.expect();
    button.dismiss_dialog();
    button.tapped();
    assert_eq!(button.view().answer, Answer::Loading);
    again.send(Ok(usage(0))).unwrap();
    pumped(&mut button).await;
    assert!(matches!(button.view().answer, Answer::Loaded(_)));
}

#[tokio::test(start_paused = true)]
async fn loaded_limits_stay_while_a_refresh_loads() {
    let host = Host::new();
    host.configuration.sign_in(false);
    host.account.limits.expect().send(Ok(usage(0))).unwrap();
    let mut button = button(&host);
    button.tapped();
    pumped(&mut button).await;
    let loaded = button.view().answer;

    let held = host.account.limits.expect();
    button.dismiss_dialog();
    button.tapped();
    assert_eq!(button.view().answer, loaded);
    drop(held);
}

#[tokio::test(start_paused = true)]
async fn a_reset_pays_then_loads_the_limits_again() {
    let host = Host::new();
    host.configuration.sign_in(false);
    host.account.limits.expect().send(Ok(usage(5_000))).unwrap();
    let mut button = button(&host);
    button.tapped();
    pumped(&mut button).await;

    let paid = host.account.resets.expect();
    let reloaded = host.account.limits.expect();
    button.reset_tapped();
    assert_eq!(button.view().answer, Answer::Loading);
    paid.send(Ok(())).unwrap();
    pumped(&mut button).await;
    reloaded.send(Ok(usage(0))).unwrap();
    pumped(&mut button).await;

    assert!(matches!(button.view().answer, Answer::Loaded(_)));
    assert_eq!(
        host.account
            .calls()
            .into_iter()
            .filter(|call| matches!(call, Call::Limits | Call::Reset))
            .collect::<Vec<_>>(),
        [Call::Limits, Call::Reset, Call::Limits]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_reset_shows_its_reason_and_loads_nothing() {
    let host = Host::new();
    host.configuration.sign_in(false);
    host.account.limits.expect().send(Ok(usage(5_000))).unwrap();
    let mut button = button(&host);
    button.tapped();
    pumped(&mut button).await;

    host.account
        .resets
        .expect()
        .send(Err(Failure::new("not enough GP")))
        .unwrap();
    button.reset_tapped();
    pumped(&mut button).await;
    assert_eq!(button.view().notice, Some(Failure::new("not enough GP")));
    assert_eq!(button.view().answer, Answer::Loading);
    button.dismiss_notice();
    assert_eq!(button.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_reset_without_the_limits_dialog_does_nothing() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let mut button = button(&host);
    button.reset_tapped();
    assert_eq!(pumped(&mut button).await, [] as [_; 0]);
    assert_eq!(host.account.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_guest_confirms_and_signs_out_to_the_sign_in_screen() {
    let host = Host::new();
    let mut button = button(&host);

    button.tapped();
    assert_eq!(button.view().dialog, Some(Dialog::SignIn));
    assert_eq!(host.configuration.calls(), [] as [_; 0]);
    button.sign_in_confirmed();
    assert_eq!(button.view().dialog, None);
    assert_eq!(
        pumped(&mut button).await,
        [Command::Navigate {
            destination: Destination::SignIn,
            single_top: true,
        }]
    );
    assert_eq!(
        host.configuration.calls(),
        [crate::testing::ConfigCall::SignOut]
    );
}

#[tokio::test(start_paused = true)]
async fn a_dismissed_sign_in_question_signs_nobody_out() {
    let host = Host::new();
    let mut button = button(&host);
    button.tapped();
    button.dismiss_dialog();
    button.sign_in_confirmed();
    assert_eq!(pumped(&mut button).await, [] as [_; 0]);
    assert_eq!(host.configuration.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_sign_out_shows_its_reason() {
    let host = Host::new();
    host.configuration.fail("sign_out");
    let mut button = button(&host);
    button.tapped();
    button.sign_in_confirmed();
    assert_eq!(pumped(&mut button).await, [] as [_; 0]);
    assert_eq!(button.view().notice, Some(Failure::new("sign_out")));
}
