//! The sign-in screen's `WebView` side: the platform surface, the cookie
//! store and the reducer's effects.

use ehviewer_screen_rules::web_view_sign_in::{Action, Effect, Outcome, State};

use super::page::{Area, Event, Page, SIGN_IN_URL, Settings};

/// The platform's `WebView`, owned by the activity and drawn over the native
/// surface. Every call may be queued for the UI thread.
pub trait Surface {
    /// Creates the `WebView` with `settings` in `area` and loads `url`.
    fn show(&mut self, area: Area, settings: &Settings, url: &str);
    /// Moves the `WebView` to `area`.
    fn place(&mut self, area: Area);
    /// Navigates the `WebView` back one page.
    fn go_back(&mut self);
    /// Loads `url` in the `WebView`; a `javascript:` URL runs the script
    /// in the current page.
    fn load_url(&mut self, url: &str);
    /// Removes the `WebView` from the screen; the platform destroys it then or
    /// a short while later.
    fn remove(&mut self);
}

/// The platform's cookie store as the sign-in sees it.
pub trait Cookies {
    /// A Cloudflare clearance is stored.
    fn cloudflare_bypassed(&self) -> bool;
    /// Both identity cookies are stored.
    fn signed_in(&self) -> bool;
    /// Writes the cookies to persistent storage.
    fn flush(&self);
}

/// A step the screen's host runs; the host reports the answer of the steps
/// that have one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Request {
    /// Begin a session attempt, keep its token and call
    /// [`Screen::attempt_begun`].
    BeginSignIn,
    /// Turn the "Desktop site" setting off.
    DisableDesktopSite,
    /// Complete the session attempt with the follow-up requests (the cookies
    /// are flushed already) and call [`Screen::sign_in_finished`].
    CompleteSignIn,
    /// Leave the screen.
    PopBack,
}

/// The sign-in screen over a platform `WebView`.
#[derive(Debug)]
pub struct Screen<S, C> {
    surface: S,
    cookies: C,
    settings: Settings,
    state: State,
    page: Page,
    area: Option<Area>,
    watching: bool,
    shown: bool,
    removed: bool,
}

impl<S: Surface, C: Cookies> Screen<S, C> {
    /// A screen that has not launched, for a `WebView` configured with
    /// `settings`.
    pub fn new(surface: S, cookies: C, settings: Settings) -> Self {
        Self {
            surface,
            cookies,
            settings,
            state: State::new(),
            page: Page::new(),
            area: None,
            watching: false,
            shown: false,
            removed: false,
        }
    }

    /// The screen launched.
    pub fn launched(&mut self) -> Vec<Request> {
        self.act(Action::Launched)
    }

    /// The session attempt began; the `WebView` shows once there is an area.
    pub fn attempt_begun(&mut self) -> Vec<Request> {
        self.act(Action::AttemptBegun)
    }

    /// The completion ended; a committed sign-in removes the `WebView`.
    pub fn sign_in_finished(&mut self, outcome: Outcome) -> Vec<Request> {
        self.act(Action::SignInFinished(outcome))
    }

    /// The rectangle the UI gives the page, below the app bar and inside the
    /// insets. The first area shows the `WebView` when the attempt began;
    /// every later area moves it.
    pub fn place(&mut self, area: Area) {
        self.area = Some(area);
        if self.shown {
            self.surface.place(area);
        } else {
            self.show();
        }
    }

    /// A page event. The page's loading state reaches the reducer each time
    /// it changes between loading and finished.
    pub fn event(&mut self, event: Event) -> Vec<Request> {
        let was_loading = self.page.is_loading();
        self.page.apply(event);
        if self.watching && was_loading != self.page.is_loading() {
            self.act(self.page_changed())
        } else {
            Vec::new()
        }
    }

    /// Back: the `WebView` goes back one page and this returns `true`; with
    /// no page to go back to it returns `false` and the screen leaves.
    pub fn back(&mut self) -> bool {
        let inside = self.shown && self.page.can_go_back();
        if inside {
            self.surface.go_back();
        }
        inside
    }

    /// Removes the `WebView` when the screen leaves with it still showing.
    pub fn leave(&mut self) {
        self.remove();
    }

    /// What the events say about the page.
    #[must_use]
    pub const fn page(&self) -> &Page {
        &self.page
    }

    /// Whether the `WebView` is showing.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.shown
    }

    /// The report of the page's loading state. The cookie store is read only
    /// when a page finished: the reducer ignores the facts otherwise.
    fn page_changed(&self) -> Action {
        let finished = !self.page.is_loading();
        Action::PageChanged {
            finished,
            cloudflare_bypassed: finished && self.cookies.cloudflare_bypassed(),
            signed_in: finished && self.cookies.signed_in(),
        }
    }

    fn act(&mut self, action: Action) -> Vec<Request> {
        let effects = self.state.update(action);
        let requests = self.run(effects);
        self.show();
        requests
    }

    fn run(&mut self, effects: Vec<Effect>) -> Vec<Request> {
        let mut requests = Vec::new();
        for effect in effects {
            match effect {
                Effect::BeginSignIn => requests.push(Request::BeginSignIn),
                Effect::WatchPages => {
                    self.watching = true;
                    let effects = self.state.update(self.page_changed());
                    requests.extend(self.run(effects));
                }
                Effect::DisableDesktopSite => requests.push(Request::DisableDesktopSite),
                Effect::CompleteSignIn => {
                    self.cookies.flush();
                    requests.push(Request::CompleteSignIn);
                }
                Effect::DestroyWebView => self.remove(),
                Effect::PopBack => requests.push(Request::PopBack),
            }
        }
        requests
    }

    fn show(&mut self) {
        if let Some(area) = self.area
            && self.state.view().show_web_view
            && !self.shown
            && !self.removed
        {
            self.surface.show(area, &self.settings, SIGN_IN_URL);
            self.shown = true;
        }
    }

    fn remove(&mut self) {
        if self.shown {
            self.surface.remove();
        }
        self.shown = false;
        self.removed = true;
    }
}
