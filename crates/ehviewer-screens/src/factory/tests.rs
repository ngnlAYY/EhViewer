use ehviewer_domain::screen::shell::destination::Screen;
use ehviewer_domain::screen::shell::intent::Intent;
use ehviewer_domain::screen::shell::{Action, Config, Platform};
use ehviewer_effects::request::Request;

use super::Screens;
use crate::env::Failure;
use crate::navigator::{Navigator, Target};
use crate::sign_in::{REGISTRATION_URL, SignInModel};
use crate::testing::{Call, Host, settle};
use crate::web_view_sign_in::WebViewSignInModel;

fn config(need_sign_in: bool) -> Config {
    Config {
        need_sign_in,
        launch_page: 0,
        has_network: true,
        benchmark: false,
        authentication_supported: false,
        app_link_verify_tip_shown: true,
        metered_warning: false,
        platform: Platform {
            at_least_r: true,
            at_least_q: true,
            at_least_s: true,
        },
    }
}

fn start(host: &std::sync::Arc<Host>, need_sign_in: bool) -> Navigator {
    Navigator::start(
        host.clone(),
        Box::new(Screens),
        host.take_events(),
        config(need_sign_in),
        None,
        Intent::Main,
    )
    .unwrap()
    .0
}

#[tokio::test(start_paused = true)]
async fn the_sign_in_destination_has_the_sign_in_model() {
    let host = Host::new();
    let mut navigator = start(&host, true);
    let id = navigator.view().stack[0].id;

    let model = navigator.model_mut::<SignInModel>(id).unwrap();
    model.set_username("reader".to_owned());
    model.set_password("hunter2".to_owned());
    assert!(
        host.account
            .sign_in
            .expect()
            .send(Err(Failure::new("no")))
            .is_ok()
    );
    model.submit();
    settle().await;
    navigator.pump();

    assert_eq!(
        host.account.calls(),
        [Call::SignIn("reader".to_owned(), "hunter2".to_owned())]
    );
    let dialog = navigator.model::<SignInModel>(id).unwrap().view().dialog;
    assert_eq!(dialog.unwrap().message, "no");
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[0].saved,
        Some(crate::navigator::Saved::SignIn(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn the_links_go_through_the_platform_and_the_stack() {
    let host = Host::with_page();
    assert!(
        host.account
            .begin
            .expect()
            .send(Err(Failure::new("store")))
            .is_ok()
    );
    let mut navigator = start(&host, true);
    let id = navigator.view().stack[0].id;

    let model = navigator.model_mut::<SignInModel>(id).unwrap();
    model.open_registration();
    model.open_web_view();
    navigator.pump();

    assert_eq!(
        host.effects.requests(),
        [Request::OpenUrl(REGISTRATION_URL.to_owned())]
    );
    let stack = navigator.view().stack;
    assert_eq!(stack.len(), 2);
    assert_eq!(stack[1].destination, Target::WebViewSignIn);
    assert_eq!(navigator.shell().current(), Screen::WebViewSignIn);
    assert!(navigator.model::<WebViewSignInModel>(stack[1].id).is_some());
}

#[tokio::test(start_paused = true)]
async fn the_other_destinations_have_no_model_yet() {
    let host = Host::new();
    let mut navigator = start(&host, false);
    let id = navigator.view().stack[0].id;
    assert!(navigator.model::<SignInModel>(id).is_none());
    navigator.dispatch(Action::NavDrawerSettled { open: false });
    navigator.pump();
}
