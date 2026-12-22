//! The sign-in page over a fake surface and a fake cookie store.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ehviewer_screen_rules::web_view_sign_in::Outcome;
use ehviewer_signin::web_page::{
    Area, Cookies, Event, Page, Request, SIGN_IN_URL, Screen, Settings, Surface,
};

const AREA: Area = Area {
    left: 0,
    top: 168,
    width: 1080,
    height: 1900,
};
const MOVED: Area = Area {
    left: 0,
    top: 168,
    width: 1080,
    height: 1500,
};

#[derive(Clone, Debug, Eq, PartialEq)]
enum Call {
    Show(Area, String),
    Place(Area),
    GoBack,
    Load(String),
    Remove,
    Flush,
}

type Log = Rc<RefCell<Vec<Call>>>;

struct FakeSurface(Log);

impl Surface for FakeSurface {
    fn show(&mut self, area: Area, settings: &Settings, url: &str) {
        assert!(settings.javascript_enabled);
        self.0.borrow_mut().push(Call::Show(area, url.to_owned()));
    }
    fn place(&mut self, area: Area) {
        self.0.borrow_mut().push(Call::Place(area));
    }
    fn go_back(&mut self) {
        self.0.borrow_mut().push(Call::GoBack);
    }
    fn load_url(&mut self, url: &str) {
        self.0.borrow_mut().push(Call::Load(url.to_owned()));
    }
    fn remove(&mut self) {
        self.0.borrow_mut().push(Call::Remove);
    }
}

#[derive(Clone)]
struct FakeCookies {
    log: Log,
    cloudflare: Rc<Cell<bool>>,
    signed_in: Rc<Cell<bool>>,
    reads: Rc<Cell<u32>>,
}

impl Cookies for FakeCookies {
    fn cloudflare_bypassed(&self) -> bool {
        self.reads.set(self.reads.get() + 1);
        self.cloudflare.get()
    }
    fn signed_in(&self) -> bool {
        self.reads.set(self.reads.get() + 1);
        self.signed_in.get()
    }
    fn flush(&self) {
        self.log.borrow_mut().push(Call::Flush);
    }
}

struct Fixture {
    screen: Screen<FakeSurface, FakeCookies>,
    log: Log,
    cookies: FakeCookies,
}

fn fixture() -> Fixture {
    let log = Log::default();
    let cookies = FakeCookies {
        log: log.clone(),
        cloudflare: Rc::default(),
        signed_in: Rc::default(),
        reads: Rc::default(),
    };
    Fixture {
        screen: Screen::new(
            FakeSurface(log.clone()),
            cookies.clone(),
            Settings::new("131.0.6778.39"),
        ),
        log,
        cookies,
    }
}

fn started() -> Event {
    Event::Started {
        url: SIGN_IN_URL.to_owned(),
    }
}

fn finished() -> Event {
    Event::Finished {
        url: SIGN_IN_URL.to_owned(),
    }
}

/// A launched screen whose attempt began and whose area is set.
fn watching() -> Fixture {
    let mut fixture = fixture();
    assert_eq!(fixture.screen.launched(), [Request::BeginSignIn]);
    fixture.screen.place(AREA);
    assert_eq!(fixture.screen.attempt_begun(), [] as [_; 0]);
    fixture
}

#[test]
fn settings_enable_scripts_and_pinch_zoom_with_the_mobile_user_agent() {
    let settings = Settings::new("131.0.6778.39");
    assert!(settings.built_in_zoom_controls);
    assert!(!settings.display_zoom_controls);
    assert!(settings.javascript_enabled);
    assert!(
        settings
            .user_agent
            .contains("Chrome/131.0.0.0 Mobile Safari")
    );
    assert!(settings.user_agent.contains("Android"));
}

#[test]
fn the_page_tracks_loading_url_and_history() {
    let mut page = Page::default();
    assert!(page.is_loading());
    assert_eq!((page.url(), page.can_go_back()), (None, false));
    page.apply(started());
    assert!(page.is_loading());
    assert_eq!(page.url(), Some(SIGN_IN_URL));
    page.apply(Event::History { can_go_back: true });
    assert!(page.can_go_back());
    page.apply(Event::Finished {
        url: "https://forums.e-hentai.org/".to_owned(),
    });
    assert!(!page.is_loading());
    assert_eq!(page.url(), Some("https://forums.e-hentai.org/"));
    page.apply(started());
    assert!(page.is_loading());
}

#[test]
fn a_gone_page_has_no_history_until_a_page_starts_again() {
    let mut page = Page::new();
    page.apply(started());
    page.apply(Event::History { can_go_back: true });
    assert!(!page.is_gone());
    page.apply(Event::Gone);
    assert!(page.is_gone());
    assert!(!page.can_go_back());
    page.apply(started());
    assert!(!page.is_gone());
}

#[test]
fn back_leaves_the_screen_once_the_page_is_gone() {
    let mut fixture = watching();
    fixture.screen.event(Event::History { can_go_back: true });
    fixture.cookies.signed_in.set(true);
    assert_eq!(fixture.screen.event(Event::Gone), [] as [_; 0]);
    assert!(!fixture.screen.back());
    assert_eq!(fixture.cookies.reads.get(), 0);
    assert!(!fixture.log.borrow().contains(&Call::GoBack));
}

#[test]
fn an_area_without_width_or_height_is_empty() {
    assert!(!AREA.is_empty());
    for (width, height) in [(0, 0), (0, 1900), (1080, 0), (-1, 1900)] {
        assert!(
            Area {
                width,
                height,
                ..AREA
            }
            .is_empty()
        );
    }
}

#[test]
fn the_web_view_shows_after_the_attempt_began_in_the_area_the_ui_gave() {
    let mut fixture = fixture();
    fixture.screen.place(AREA);
    assert_eq!(fixture.screen.launched(), [Request::BeginSignIn]);
    assert!(!fixture.screen.shown());
    assert!(fixture.log.borrow().is_empty());
    assert_eq!(fixture.screen.attempt_begun(), [] as [_; 0]);
    assert!(fixture.screen.shown());
    assert_eq!(
        *fixture.log.borrow(),
        [Call::Show(AREA, SIGN_IN_URL.to_owned())]
    );
}

#[test]
fn an_area_that_arrives_after_the_attempt_shows_the_web_view_and_later_areas_move_it() {
    let mut fixture = fixture();
    fixture.screen.launched();
    fixture.screen.attempt_begun();
    assert!(!fixture.screen.shown());
    fixture.screen.place(AREA);
    fixture.screen.place(MOVED);
    assert_eq!(
        *fixture.log.borrow(),
        [Call::Show(AREA, SIGN_IN_URL.to_owned()), Call::Place(MOVED)]
    );
}

#[test]
fn pages_that_are_still_loading_report_without_reading_the_cookies() {
    let mut fixture = watching();
    fixture.cookies.signed_in.set(true);
    assert_eq!(fixture.screen.event(started()), [] as [_; 0]);
    assert_eq!(fixture.cookies.reads.get(), 0);
}

#[test]
fn a_finished_page_with_the_identity_cookies_flushes_them_and_completes() {
    let mut fixture = watching();
    fixture.screen.event(started());
    fixture.cookies.signed_in.set(true);
    assert_eq!(fixture.screen.event(finished()), [Request::CompleteSignIn]);
    assert_eq!(fixture.log.borrow().last(), Some(&Call::Flush));
    // Pages that finish while the completion runs change nothing.
    fixture.screen.event(started());
    assert_eq!(fixture.screen.event(finished()), [] as [_; 0]);
}

#[test]
fn a_cloudflare_clearance_turns_the_desktop_site_off_and_keeps_waiting() {
    let mut fixture = watching();
    fixture.cookies.cloudflare.set(true);
    fixture.screen.event(started());
    assert_eq!(
        fixture.screen.event(finished()),
        [Request::DisableDesktopSite]
    );
    fixture.cookies.signed_in.set(true);
    fixture.screen.event(started());
    assert_eq!(
        fixture.screen.event(finished()),
        [Request::DisableDesktopSite, Request::CompleteSignIn]
    );
}

#[test]
fn a_finished_page_without_cookies_keeps_the_page_open() {
    let mut fixture = watching();
    fixture.screen.event(started());
    assert_eq!(fixture.screen.event(finished()), [] as [_; 0]);
    assert!(fixture.screen.shown());
    assert!(fixture.screen.page().url().is_some());
}

#[test]
fn a_committed_sign_in_removes_the_web_view_and_a_failed_one_also_leaves() {
    for (outcome, requests) in [
        (Outcome::Committed, vec![]),
        (Outcome::Superseded, vec![Request::PopBack]),
        (Outcome::Failed, vec![Request::PopBack]),
    ] {
        let mut fixture = watching();
        fixture.cookies.signed_in.set(true);
        fixture.screen.event(started());
        fixture.screen.event(finished());
        assert_eq!(fixture.screen.sign_in_finished(outcome), requests);
        assert!(!fixture.screen.shown());
        assert_eq!(fixture.log.borrow().last(), Some(&Call::Remove));
        // The removed WebView does not show again for a later area.
        fixture.screen.place(MOVED);
        assert!(!fixture.screen.shown());
        assert_eq!(
            fixture
                .log
                .borrow()
                .iter()
                .filter(|call| **call == Call::Remove)
                .count(),
            1
        );
    }
}

#[test]
fn a_cancelled_completion_leaves_the_web_view_to_the_screen_that_leaves() {
    let mut fixture = watching();
    fixture.cookies.signed_in.set(true);
    fixture.screen.event(started());
    fixture.screen.event(finished());
    assert_eq!(
        fixture.screen.sign_in_finished(Outcome::Cancelled),
        [] as [_; 0]
    );
    assert!(fixture.screen.shown());
    fixture.screen.leave();
    assert!(!fixture.screen.shown());
    assert_eq!(fixture.log.borrow().last(), Some(&Call::Remove));
}

#[test]
fn back_goes_through_the_history_before_it_leaves_the_page() {
    let mut fixture = watching();
    assert!(!fixture.screen.back());
    fixture.screen.event(Event::History { can_go_back: true });
    assert!(fixture.screen.back());
    assert_eq!(fixture.log.borrow().last(), Some(&Call::GoBack));
    fixture.screen.event(Event::History { can_go_back: false });
    assert!(!fixture.screen.back());
}

#[test]
fn back_before_the_web_view_shows_leaves_the_page() {
    let mut fixture = fixture();
    fixture.screen.event(Event::History { can_go_back: true });
    assert!(!fixture.screen.back());
    assert!(fixture.log.borrow().is_empty());
}

#[test]
fn leaving_removes_a_showing_web_view_once() {
    let mut fixture = watching();
    fixture.screen.leave();
    fixture.screen.leave();
    assert_eq!(fixture.log.borrow().last(), Some(&Call::Remove));
    assert_eq!(
        fixture
            .log
            .borrow()
            .iter()
            .filter(|call| **call == Call::Remove)
            .count(),
        1
    );
}

#[test]
fn events_before_the_pages_are_watched_only_update_the_page() {
    let mut fixture = fixture();
    assert_eq!(fixture.screen.event(started()), [] as [_; 0]);
    assert_eq!(fixture.screen.event(finished()), [] as [_; 0]);
    assert!(!fixture.screen.page().is_loading());
    assert_eq!(fixture.cookies.reads.get(), 0);
}
