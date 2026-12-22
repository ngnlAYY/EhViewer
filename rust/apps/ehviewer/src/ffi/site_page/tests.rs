use ehviewer_screens::navigator::{SavedEntry, SavedStack, Target};
use ehviewer_signin::web_page::{Event, Failure};

use super::{SitePageScreen, SitePageSnapshot};
use crate::ffi::Destination;
use crate::ffi::probe::{Call, Rig};
use crate::ffi::tests::{destinations, ready, until};
use crate::ffi::web_view_sign_in::{PageArea, PageLoading};

const AREA: PageArea = PageArea {
    left: 0,
    top: 168,
    width: 1080,
    height: 2232,
};

/// A shell whose stack is the home list under the page `target`, and the handle of its entry.
fn opened(
    target: Target,
    with_page: bool,
    locales: &[&str],
) -> (Rig, std::sync::Arc<SitePageScreen>) {
    let stack = SavedStack {
        version: 1,
        entries: [Target::HomePage, target]
            .into_iter()
            .map(|destination| SavedEntry {
                id: None,
                destination,
                saved: None,
            })
            .collect(),
    };
    let rig = Rig::restored(with_page, locales, Some(stack));
    let snapshot = until(&rig.shell, &rig.notices, ready);
    let screen = SitePageScreen::open(&rig.shell, snapshot.stack.last().unwrap().id);
    (rig, screen)
}

fn current(screen: &SitePageScreen) -> SitePageSnapshot {
    screen.snapshot().unwrap()
}

#[test]
fn my_tags_shows_the_page_in_the_area_without_an_apply_action() {
    let (rig, screen) = opened(Target::MyTags, true, &[]);
    let first = current(&screen);
    assert!(first.available && !first.shown && !first.can_apply);
    assert_eq!(first.notice, None);
    assert_eq!(first.loading, PageLoading::Initializing);

    screen.place(AREA);
    rig.wait(|| current(&screen).shown);
    let calls = rig.pages.calls();
    assert!(matches!(&calls[0], Call::Show(area, url)
        if area.top == 168 && url.ends_with("/mytags")));
    screen.place(PageArea { top: 200, ..AREA });
    rig.wait(|| {
        rig.pages
            .calls()
            .iter()
            .any(|call| matches!(call, Call::Place(_)))
    });
    screen.apply();
    assert!(
        !rig.pages
            .calls()
            .iter()
            .any(|call| matches!(call, Call::Load(_)))
    );
}

#[test]
fn the_pages_events_reach_the_snapshot_and_back_goes_inside_the_page() {
    let (rig, screen) = opened(Target::MyTags, true, &[]);
    screen.place(AREA);
    rig.wait(|| current(&screen).shown);

    rig.pages.report(Event::Progress { percent: 40 });
    rig.wait(|| current(&screen).loading == PageLoading::Loading { percent: 40 });
    rig.pages.report(Event::History { can_go_back: true });
    rig.wait(|| current(&screen).can_go_back);
    rig.pages.report(Event::Failed(Failure { code: -2 }));
    rig.wait(|| current(&screen).failure_code == Some(-2));
    assert!(rig.shell.back());
    assert!(rig.pages.calls().contains(&Call::GoBack));
    assert_eq!(
        destinations(&rig.shell.snapshot()),
        [Destination::HomePage, Destination::MyTags]
    );

    rig.pages.report(Event::History { can_go_back: false });
    rig.wait(|| !current(&screen).can_go_back);
    rig.pages.report(Event::Finished {
        url: "https://e-hentai.org/mytags".to_owned(),
    });
    rig.wait(|| current(&screen).loading == PageLoading::Finished);
    rig.shell.back();
    rig.wait(|| rig.pages.calls().contains(&Call::Remove));
    assert_eq!(screen.snapshot(), None);
}

#[test]
fn the_configuration_page_tips_applies_and_leaves() {
    let (rig, screen) = opened(Target::UserConfig, true, &["zh-Hans-CN"]);
    let first = current(&screen);
    assert!(first.can_apply);
    assert_eq!(first.notice.as_deref(), Some("点击右上角的对勾来保存设置"));
    screen.dismiss_notice();
    rig.wait(|| current(&screen).notice.is_none());

    screen.place(AREA);
    rig.wait(|| current(&screen).shown);
    assert!(matches!(&rig.pages.calls()[0], Call::Show(_, url) if url.ends_with("/uconfig.php")));
    screen.apply();
    rig.wait(|| screen.snapshot().is_none());
    let calls = rig.pages.calls();
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, Call::Load(script) if script.contains("apply")))
    );
    assert_eq!(calls.last(), Some(&Call::Remove));
}

#[test]
fn a_platform_without_a_page_leaves_the_screen_at_once() {
    let (rig, screen) = opened(Target::UserConfig, false, &[]);
    rig.wait(|| screen.snapshot().is_none());
    screen.place(AREA);
    screen.apply();
    screen.dismiss_notice();
    assert_eq!(screen.snapshot(), None);
}
