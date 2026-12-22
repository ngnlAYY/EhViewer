use std::sync::Arc;

use ehviewer_locks::Locked;
use ehviewer_signin::web_page::{Area, Event, Failure as PageFailure, Loading, SIGN_IN_URL};
use tokio::sync::oneshot;

use super::WebViewSignInModel;
use crate::env::Failure;
use crate::navigator::{Command, Context, EntryId, Model, Saved};
use crate::testing::{Call, Host, Surfaced, settle};
use crate::view::Changes;

const AREA: Area = Area {
    left: 0,
    top: 168,
    width: 1080,
    height: 1900,
};

fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(0),
        env: host.clone(),
        changes: Changes::new(),
    }
}

struct Rig {
    host: Arc<Host>,
    model: WebViewSignInModel,
    complete: Option<oneshot::Sender<Result<bool, Failure>>>,
}

impl Rig {
    /// The session answers the completion.
    fn complete(&mut self, result: Result<bool, Failure>) {
        let sender = self.complete.take().expect("one completion");
        assert!(sender.send(result).is_ok());
    }
}

/// A screen whose session began, over a page of known size.
async fn begun() -> Rig {
    let host = Host::with_page();
    let begin = host.account.begin.expect();
    let mut model = WebViewSignInModel::new(&context(&host));
    let (handoff, complete) = host.account.handoff();
    model.place(AREA);
    assert!(!model.view().shown);
    assert!(begin.send(Ok(handoff)).is_ok());
    settle().await;
    assert_eq!(model.pump(), [] as [_; 0]);
    Rig {
        host,
        model,
        complete: Some(complete),
    }
}

fn page(host: &Host) -> &crate::testing::Page {
    host.page.as_ref().unwrap()
}

/// A page that stopped loading with the cookie store's facts.
async fn finished(rig: &mut Rig, cloudflare_bypassed: bool, signed_in: bool) -> Vec<Command> {
    let page = page(&rig.host);
    {
        let mut facts = page.cookies.locked();
        facts.cloudflare_bypassed = cloudflare_bypassed;
        facts.signed_in = signed_in;
    }
    page.send(Event::Finished {
        url: SIGN_IN_URL.to_owned(),
    });
    settle().await;
    rig.model.pump()
}

fn loading(rig: &Rig) {
    page(&rig.host).send(Event::Started {
        url: SIGN_IN_URL.to_owned(),
    });
}

#[tokio::test(start_paused = true)]
async fn a_committed_sign_in_removes_the_webview_and_later_pages_do_nothing() {
    let mut rig = begun().await;
    assert_eq!(
        page(&rig.host).surfaced(),
        [Surfaced::Show(AREA, SIGN_IN_URL.to_owned())]
    );
    assert!(rig.model.view().shown);

    loading(&rig);
    page(&rig.host).cookies.locked().signed_in = true;
    assert_eq!(rig.model.pump(), [] as [_; 0]);
    assert_eq!(rig.model.view().loading, Loading::Loading { percent: 0 });
    assert_eq!(finished(&mut rig, true, false).await, [] as [_; 0]);
    loading(&rig);
    assert_eq!(finished(&mut rig, false, true).await, [] as [_; 0]);
    rig.complete(Ok(true));
    settle().await;
    assert_eq!(rig.model.pump(), [Command::SignedIn]);
    loading(&rig);
    assert_eq!(finished(&mut rig, true, true).await, [] as [_; 0]);

    assert_eq!(
        rig.host.account.calls(),
        [Call::Begin, Call::DesktopOff, Call::Complete]
    );
    assert_eq!(page(&rig.host).cookies.locked().flushes, 1);
    assert_eq!(page(&rig.host).surfaced().last(), Some(&Surfaced::Remove));
    assert!(!rig.model.view().shown);
}

#[tokio::test(start_paused = true)]
async fn a_superseded_sign_in_leaves_the_screen() {
    let mut rig = begun().await;
    assert_eq!(finished(&mut rig, true, true).await, [] as [_; 0]);
    rig.complete(Ok(false));
    settle().await;

    assert_eq!(rig.model.pump(), [Command::Pop]);
    assert_eq!(page(&rig.host).surfaced().last(), Some(&Surfaced::Remove));
    assert_eq!(
        rig.host.account.calls(),
        [Call::Begin, Call::DesktopOff, Call::Complete]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_sign_in_removes_the_webview_and_leaves_the_screen() {
    let mut rig = begun().await;
    finished(&mut rig, false, true).await;
    rig.complete(Err(Failure::new("offline")));
    settle().await;

    assert_eq!(rig.model.pump(), [Command::Pop]);
    assert_eq!(page(&rig.host).surfaced().last(), Some(&Surfaced::Remove));
    assert_eq!(rig.host.account.calls(), [Call::Begin, Call::Complete]);
}

#[tokio::test(start_paused = true)]
async fn a_screen_that_leaves_during_the_completion_removes_its_webview() {
    let mut rig = begun().await;
    finished(&mut rig, false, true).await;
    let host = Arc::clone(&rig.host);
    drop(rig);

    assert_eq!(page(&host).surfaced().last(), Some(&Surfaced::Remove));
    assert_eq!(host.account.calls(), [Call::Begin, Call::Complete]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_setting_write_does_not_stop_the_sign_in() {
    let mut rig = begun().await;
    *rig.host.account.desktop_off.locked() = Some(Failure::new("disk"));

    finished(&mut rig, true, true).await;

    assert_eq!(
        rig.host.account.calls(),
        [Call::Begin, Call::DesktopOff, Call::Complete]
    );
}

#[tokio::test(start_paused = true)]
async fn back_navigates_inside_the_page_while_it_has_history() {
    let mut rig = begun().await;
    assert!(!rig.model.back());
    assert!(!Model::handles_back(&rig.model));
    page(&rig.host).send(Event::History { can_go_back: true });
    rig.model.pump();
    assert!(rig.model.view().can_go_back);
    assert!(Model::handles_back(&rig.model));

    assert!(Model::back(&mut rig.model));

    assert_eq!(page(&rig.host).surfaced().last(), Some(&Surfaced::GoBack));
}

#[tokio::test(start_paused = true)]
async fn the_pages_failure_is_part_of_the_view() {
    let mut rig = begun().await;
    page(&rig.host).send(Event::Failed(PageFailure { code: -2 }));
    rig.model.pump();
    assert_eq!(rig.model.view().failure, Some(PageFailure { code: -2 }));
}

#[tokio::test(start_paused = true)]
async fn the_area_moves_the_shown_webview() {
    let mut rig = begun().await;
    let moved = Area {
        height: 1500,
        ..AREA
    };
    rig.model.place(moved);
    assert_eq!(
        page(&rig.host).surfaced().last(),
        Some(&Surfaced::Place(moved))
    );
}

#[tokio::test(start_paused = true)]
async fn a_session_that_cannot_begin_leaves_the_screen() {
    let host = Host::with_page();
    assert!(
        host.account
            .begin
            .expect()
            .send(Err(Failure::new("store")))
            .is_ok()
    );
    let mut model = WebViewSignInModel::new(&context(&host));
    settle().await;

    assert_eq!(model.pump(), [Command::Pop]);
    assert!(!model.view().shown);
}

#[tokio::test(start_paused = true)]
async fn a_platform_without_a_webview_leaves_the_screen_at_once() {
    let host = Host::new();
    let mut model = WebViewSignInModel::new(&context(&host));

    assert_eq!(model.pump(), [Command::Pop]);
    let view = model.view();
    assert!(!view.available);
    assert!(!view.shown);
    model.place(AREA);
    assert!(!model.back());
    assert!(!Model::handles_back(&model));
    assert_eq!(host.account.calls(), [] as [_; 0]);
    assert_eq!(model.saved(), Saved::Blank);
    assert!(format!("{model:?}").contains("WebViewSignInModel"));
    model.answered(0, crate::navigator::Answer::Done);
}
