use ehviewer_domain::destination::Destination;
use ehviewer_effects::request::Request;
use ehviewer_signin::state::JobId;

use super::{FailureDialog, REGISTRATION_URL, SignInModel};
use crate::env::Failure;
use crate::navigator::{Command, Context, EntryId, Model, Saved};
use crate::testing::{Call, Host, settle};
use crate::view::Changes;

fn context(host: &std::sync::Arc<Host>) -> Context {
    Context {
        id: EntryId::new(0),
        env: host.clone(),
        changes: Changes::new(),
    }
}

fn rig() -> (std::sync::Arc<Host>, SignInModel) {
    let host = Host::new();
    let mut model = SignInModel::new(&context(&host), None);
    model.set_username("reader".to_owned());
    model.set_password("hunter2".to_owned());
    (host, model)
}

async fn settled(model: &mut SignInModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

#[tokio::test(start_paused = true)]
async fn an_accepted_sign_in_keeps_the_spinner_for_the_navigation_that_follows() {
    let (host, mut model) = rig();
    let answer = host.account.sign_in.expect();

    model.submit();
    settle().await;

    assert_eq!(
        host.account.calls(),
        [Call::SignIn("reader".to_owned(), "hunter2".to_owned())]
    );
    assert!(model.view().form.progress_indicator_visible);
    assert!(model.view().form.busy);
    assert_eq!(model.view().focus_clears, 1);
    answer.send(Ok(true)).unwrap();
    assert_eq!(settled(&mut model).await, [Command::SignedIn]);
    assert!(!model.view().form.busy);
    assert!(model.view().form.progress_indicator_visible);
}

#[tokio::test(start_paused = true)]
async fn a_running_sign_in_ignores_another_submission_and_guest_mode() {
    let (host, mut model) = rig();
    let answer = host.account.sign_in.expect();

    model.submit();
    model.submit();
    model.enter_guest();
    settle().await;

    assert_eq!(host.account.calls().len(), 1);
    answer.send(Ok(true)).unwrap();
    settled(&mut model).await;
    assert!(!model.view().form.busy);
}

#[tokio::test(start_paused = true)]
async fn an_obsolete_sign_in_hides_the_spinner() {
    let (host, mut model) = rig();
    host.account.sign_in.expect().send(Ok(false)).unwrap();

    model.submit();
    settled(&mut model).await;

    assert!(!model.view().form.progress_indicator_visible);
    assert!(!model.view().form.busy);
}

#[tokio::test(start_paused = true)]
async fn a_failed_sign_in_shows_its_text_and_stays_busy_until_the_dialog_closes() {
    let (host, mut model) = rig();
    host.account
        .sign_in
        .expect()
        .send(Err(Failure::new("unreachable")))
        .unwrap();

    model.submit();
    settled(&mut model).await;

    let view = model.view();
    assert_eq!(
        view.dialog,
        Some(FailureDialog {
            failure: Failure::new("unreachable")
        })
    );
    assert!(!view.form.progress_indicator_visible);
    assert!(view.form.busy);
    assert_eq!(view.focus_clears, 2);

    model.dismiss_failure();
    assert_eq!(model.view().dialog, None);
    assert!(!model.view().form.busy);
    model.dismiss_failure();

    let again = host.account.sign_in.expect();
    model.submit();
    settle().await;
    assert_eq!(host.account.calls().len(), 2);
    assert!(model.view().form.busy);
    drop(again);
}

#[tokio::test(start_paused = true)]
async fn empty_fields_are_errors_that_stay_until_the_next_submission() {
    let host = Host::new();
    let mut model = SignInModel::new(&context(&host), None);

    model.submit();
    assert!(model.view().form.show_username_error);
    model.set_username("reader".to_owned());
    assert!(model.view().form.show_username_error);
    model.submit();
    assert!(!model.view().form.show_username_error);
    assert!(model.view().form.show_password_error);
    assert_eq!(host.account.calls(), [] as [_; 0]);
    assert!(!model.view().form.busy);
    assert_eq!(model.username(), "reader");
    assert_eq!(model.password(), "");
}

#[tokio::test(start_paused = true)]
async fn guest_mode_is_busy_until_its_request_ends() {
    let (host, mut model) = rig();
    let answer = host.account.guest.expect();

    model.enter_guest();
    settle().await;

    assert_eq!(host.account.calls(), [Call::Guest]);
    assert!(model.view().form.busy);
    assert!(!model.view().form.progress_indicator_visible);
    answer.send(Ok(())).unwrap();
    settled(&mut model).await;
    assert!(!model.view().form.busy);
}

#[tokio::test(start_paused = true)]
async fn a_failed_guest_request_releases_the_screen() {
    let (host, mut model) = rig();
    host.account
        .guest
        .expect()
        .send(Err(Failure::new("store")))
        .unwrap();

    model.enter_guest();
    settled(&mut model).await;

    assert!(!model.view().form.busy);
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_links_only_open() {
    let (host, mut model) = rig();

    model.open_registration();
    model.open_web_view();
    let commands = model.pump();

    assert_eq!(
        commands,
        [
            Command::Platform {
                request: Request::OpenUrl(REGISTRATION_URL.to_owned()),
                tag: 0
            },
            Command::Navigate {
                destination: Destination::WebViewSignIn,
                single_top: false
            }
        ]
    );
    assert_eq!(host.account.calls(), [] as [_; 0]);
    assert!(!model.view().form.busy);
    model.answered(0, crate::navigator::Answer::Done);
    assert_eq!(model.view().notice, None);
    model.answered(
        0,
        crate::navigator::Answer::Failed(ehviewer_effects::port::Error::NoHandler),
    );
    assert_eq!(
        model.view().notice,
        Some(Failure::keyed(ehviewer_i18n::Str::NoBrowserInstalled))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_visibility_button_switches_the_icon() {
    let (_host, mut model) = rig();
    assert!(model.view().form.password_hidden);
    model.toggle_password_visibility();
    assert!(!model.view().form.password_hidden);
    model.toggle_password_visibility();
    assert!(model.view().form.password_hidden);
}

#[tokio::test(start_paused = true)]
async fn a_restarted_screen_keeps_the_spinner_but_not_the_job_or_the_fields() {
    let (host, mut model) = rig();
    drop(host.account.sign_in.expect());
    model.submit();
    let saved = model.saved();
    assert!(matches!(saved, Saved::SignIn(_)));

    let restored = SignInModel::new(&context(&host), Some(&saved));

    assert!(restored.view().form.progress_indicator_visible);
    assert!(!restored.view().form.busy);
    assert_eq!(restored.username(), "");
    assert_eq!(restored.password(), "");
}

#[tokio::test(start_paused = true)]
async fn saved_state_that_is_not_the_screens_starts_the_screen_afresh() {
    let host = Host::new();
    let other = SignInModel::new(&context(&host), Some(&Saved::Blank));
    assert!(!other.view().form.progress_indicator_visible);

    let mut parts = SignInModel::new(&context(&host), None).state.parts();
    parts.job = Some((ehviewer_signin::state::JobPhase::Password, JobId::new(5)));
    let unusable = SignInModel::new(&context(&host), Some(&Saved::SignIn(parts)));
    assert!(!unusable.view().form.busy);
}

#[tokio::test(start_paused = true)]
async fn the_fields_never_reach_debug_output() {
    let (_host, model) = rig();
    let text = format!("{model:?}");
    assert!(!text.contains("hunter2"));
    assert!(!text.contains("reader"));
}

#[tokio::test(start_paused = true)]
async fn guest_mode_lifts_the_gate_only_when_the_session_took_it() {
    let (host, mut model) = rig();
    host.account.guest.expect().send(Ok(())).unwrap();
    model.enter_guest();
    assert_eq!(settled(&mut model).await, [Command::SignedIn]);

    host.account
        .guest
        .expect()
        .send(Err(crate::env::Failure::new("no")))
        .unwrap();
    model.enter_guest();
    assert_eq!(settled(&mut model).await, [] as [_; 0]);
}
