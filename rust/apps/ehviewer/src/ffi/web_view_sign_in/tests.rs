use ehviewer_screens::navigator::Model;
use ehviewer_screens::web_view_sign_in::WebViewSignInModel;
use ehviewer_signin::web_page::Event;

use super::{PageArea, WebViewSignInScreen};
use crate::ffi::Destination;
use crate::ffi::probe::{Call, Rig};
use crate::ffi::sign_in::SignInScreen;
use crate::ffi::tests::{destinations, ready, until};

const AREA: PageArea = PageArea {
    left: 0,
    top: 0,
    width: 1080,
    height: 2400,
};

/// Opens the `WebView` sign-in screen and returns the handle of its entry.
fn opened(rig: &Rig) -> std::sync::Arc<WebViewSignInScreen> {
    let gated = until(&rig.shell, &rig.notices, ready);
    SignInScreen::open(&rig.shell, gated.stack[0].id).open_web_view();
    let snapshot = until(&rig.shell, &rig.notices, |snapshot| {
        snapshot.stack.len() == 2
    });
    assert_eq!(snapshot.stack[1].destination, Destination::WebViewSignIn);
    WebViewSignInScreen::open(&rig.shell, snapshot.stack[1].id)
}

fn shown(rig: &Rig) -> bool {
    rig.pages
        .calls()
        .iter()
        .any(|call| matches!(call, Call::Show(..)))
}

fn handles_back(screen: &WebViewSignInScreen) -> Option<bool> {
    screen
        .access
        .read(|model: &WebViewSignInModel| Model::handles_back(model))
}

#[test]
fn the_page_shows_once_the_attempt_began_and_the_area_is_known() {
    let rig = Rig::new(true, &[]);
    let screen = opened(&rig);
    let first = screen.snapshot().unwrap();
    assert!(first.available);

    screen.place(AREA);
    rig.wait(|| shown(&rig));
    let calls = rig.pages.calls();
    assert!(matches!(&calls[0], Call::Show(_, url) if url.contains("act=Login")));

    screen.place(PageArea { top: 80, ..AREA });
    rig.wait(|| {
        rig.pages
            .calls()
            .iter()
            .any(|call| matches!(call, Call::Place(_)))
    });
}

#[test]
fn the_pages_events_reach_the_snapshot_and_back_goes_inside_the_page() {
    let rig = Rig::new(true, &[]);
    let screen = opened(&rig);
    screen.place(AREA);
    rig.wait(|| shown(&rig));

    rig.pages.report(Event::History { can_go_back: true });
    rig.wait(|| handles_back(&screen) == Some(true));
    assert!(rig.shell.back());
    assert!(rig.pages.calls().contains(&Call::GoBack));
    assert_eq!(destinations(&rig.shell.snapshot()).len(), 2);

    rig.pages.report(Event::History { can_go_back: false });
    rig.wait(|| handles_back(&screen) == Some(false));
    assert!(rig.shell.back());
    assert_eq!(destinations(&rig.shell.snapshot()), [Destination::SignIn]);
    rig.wait(|| rig.pages.calls().contains(&Call::Remove));
    assert_eq!(screen.snapshot(), None);
}

#[test]
fn a_platform_without_a_page_leaves_the_screen_at_once() {
    let rig = Rig::new(false, &[]);
    let gated = until(&rig.shell, &rig.notices, ready);
    SignInScreen::open(&rig.shell, gated.stack[0].id).open_web_view();
    rig.wait(|| destinations(&rig.shell.snapshot()) == [Destination::SignIn]);
    let screen = WebViewSignInScreen::open(&rig.shell, gated.stack[0].id);
    assert_eq!(screen.snapshot(), None);
    screen.place(AREA);
    assert_eq!(screen.snapshot(), None);
}
