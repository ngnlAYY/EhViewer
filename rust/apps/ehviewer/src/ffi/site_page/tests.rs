use ehviewer_screens::navigator::{Model, SavedEntry, SavedStack, Target};
use ehviewer_screens::settings::site_page::SitePageModel;
use ehviewer_signin::web_page::Event;

use super::{SitePageScreen, SitePageSnapshot};
use crate::ffi::Destination;
use crate::ffi::probe::{Call, Rig};
use crate::ffi::tests::{destinations, ready, until};
use crate::ffi::web_view_sign_in::PageArea;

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

fn shown(rig: &Rig) -> bool {
    rig.pages
        .calls()
        .iter()
        .any(|call| matches!(call, Call::Show(..)))
}

fn handles_back(screen: &SitePageScreen) -> Option<bool> {
    screen
        .access
        .read(|model: &SitePageModel| Model::handles_back(model))
}

#[test]
fn my_tags_shows_the_page_in_the_area_without_an_apply_action() {
    let (rig, screen) = opened(Target::MyTags, true, &[]);
    let first = current(&screen);
    assert!(first.available && !first.can_apply);
    assert_eq!(rig.pages.calls(), [] as [_; 0]);
    assert_eq!(first.notice, None);

    screen.place(AREA);
    rig.wait(|| shown(&rig));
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
    rig.wait(|| shown(&rig));

    rig.pages.report(Event::History { can_go_back: true });
    rig.wait(|| handles_back(&screen) == Some(true));
    assert!(rig.shell.back());
    assert!(rig.pages.calls().contains(&Call::GoBack));
    assert_eq!(
        destinations(&rig.shell.snapshot()),
        [Destination::HomePage, Destination::MyTags]
    );

    rig.pages.report(Event::History { can_go_back: false });
    rig.wait(|| handles_back(&screen) == Some(false));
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
    rig.wait(|| shown(&rig));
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
