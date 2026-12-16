//! A shell over a platform with a recording sign-in page, for the tests of
//! the screens' handles.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ehviewer_screens::env::{Cookies, Event, Settings, Sink, Surface, WebPage, WebPages};
use ehviewer_signin::web_page::Area;

use super::Shell;
use super::launch;
use super::tests::{FACTS, Notice, started};
use crate::services::testing::{closed_origin, routes};
use crate::services::{Desktop, Environment, Host, Identity, Services, Target};

/// What the page's surface was asked, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Call {
    Show(Area, String),
    Place(Area),
    GoBack,
    Load(String),
    Remove,
}

/// What the page's surface recorded and the sink of its events.
#[derive(Default)]
struct State {
    calls: Mutex<Vec<Call>>,
    sink: Mutex<Option<Sink>>,
}

impl State {
    fn record(&self, call: Call) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(call);
    }
}

/// The page the platform opens: it records the surface's calls and keeps the
/// sink of the page's events.
#[derive(Clone, Default)]
pub(super) struct Pages(Arc<State>);

impl Pages {
    pub(super) fn calls(&self) -> Vec<Call> {
        self.0
            .calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The page reports `event`.
    pub(super) fn report(&self, event: Event) {
        let sink = self
            .0
            .sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .expect("the page was opened");
        sink(event);
    }
}

struct Recording(Arc<State>);

impl Surface for Recording {
    fn show(&mut self, area: Area, _settings: &Settings, url: &str) {
        self.0.record(Call::Show(area, url.to_owned()));
    }

    fn place(&mut self, area: Area) {
        self.0.record(Call::Place(area));
    }

    fn go_back(&mut self) {
        self.0.record(Call::GoBack);
    }

    fn load_url(&mut self, url: &str) {
        self.0.record(Call::Load(url.to_owned()));
    }

    fn remove(&mut self) {
        self.0.record(Call::Remove);
    }
}

struct Jar;

impl Cookies for Jar {
    fn cloudflare_bypassed(&self) -> bool {
        false
    }

    fn signed_in(&self) -> bool {
        false
    }

    fn flush(&self) {}
}

impl WebPages for Pages {
    fn open(&self, events: Sink) -> Option<WebPage> {
        *self.0.sink.lock().unwrap_or_else(PoisonError::into_inner) = Some(events);
        Some(WebPage {
            surface: Box::new(Recording(Arc::clone(&self.0))),
            cookies: Box::new(Jar),
            settings: Settings::new("141.0.0.0"),
        })
    }
}

/// A desktop platform whose `WebView` is [`Pages`].
struct Paged {
    desktop: Desktop,
    pages: Option<Pages>,
}

impl Host for Paged {
    fn environment(&self) -> &Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        self.pages
            .clone()
            .map(|pages| Arc::new(pages) as Arc<dyn WebPages>)
    }
}

/// A shell over services whose session needs a sign-in; the sites are a
/// closed loopback port.
pub(super) struct Rig {
    pub shell: Arc<Shell>,
    pub notices: Receiver<Notice>,
    pub pages: Pages,
}

impl Rig {
    pub(super) fn new(with_page: bool, locales: &[&str]) -> Self {
        Self::restored(with_page, locales, None)
    }

    /// A rig whose navigator restores the stack `restored`.
    pub(super) fn restored(
        with_page: bool,
        locales: &[&str],
        restored: Option<ehviewer_screens::navigator::SavedStack>,
    ) -> Self {
        let pages = Pages::default();
        let page_host = with_page.then(|| pages.clone());
        let (shell, notices) = started(locales, move || {
            let root = tempfile::tempdir().unwrap();
            let desktop = Desktop::new(root.path()).with_routes(routes(&closed_origin()));
            let services = Services::start(&Paged {
                desktop,
                pages: page_host,
            })
            .unwrap();
            services.wait_for_background();
            let started = launch::begin(&Arc::new(services), FACTS, restored);
            // The directory outlives the test process's use of the services.
            std::mem::forget(root);
            started
        });
        Self {
            shell,
            notices,
            pages,
        }
    }

    /// Waits for notices until `done` holds.
    pub(super) fn wait(&self, done: impl Fn() -> bool) {
        while !done() {
            self.notices.recv_timeout(Duration::from_secs(10)).unwrap();
        }
    }
}
