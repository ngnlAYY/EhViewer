//! The `WebView` sign-in screen's model: signing in through the site's own
//! page.
//!
//! [`WebViewSignInModel`] wraps `ehviewer_signin::web_page::Screen`, which
//! decides when the page is shown, what its loading state and the cookie
//! store's facts mean and what the screen does next, and runs the session
//! steps it asks for through the host's `Account`:
//!
//! - launching the screen begins a session sign-in, which clears the previous
//!   identity and returns a one-shot [`Handoff`];
//! - once a finished page shows the identity cookies, the cookie store is
//!   flushed and the handoff completes the session's sign-in;
//! - a finished page that shows the Cloudflare clearance turns the stored
//!   "Desktop site" setting off, which the transport reads at its next request;
//! - a committed sign-in removes the `WebView`, and the application root
//!   navigates on; a superseded or failed one also leaves the screen.
//!
//! The platform owns the `WebView` and reports its events through the sink the
//! model gives `WebPages::open`. A host without a `WebView` makes the screen
//! leave at once. Leaving the back stack removes the `WebView`.

use std::fmt;

use ehviewer_domain::screen::web_view_sign_in::Outcome;
use ehviewer_signin::web_page::{Area, Event, Failure as PageFailure, Loading, Request, Screen};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::env::{Cookies, Failure, Handoff, Sink, Surface, WebPage};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// What the screen shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct View {
    /// Whether the platform has a `WebView` for the page.
    pub available: bool,
    /// Whether the `WebView` is on the screen.
    pub shown: bool,
    /// The page's loading state.
    pub loading: Loading,
    /// Whether back navigates inside the page.
    pub can_go_back: bool,
    /// The failure the page last reported, until the next page starts.
    pub failure: Option<PageFailure>,
}

enum Message {
    Begun(Result<Box<dyn Handoff>, Failure>),
    Completed(Result<bool, Failure>),
}

/// The platform's surface and cookie store as the page's screen reads them.
struct PlatformSurface(Box<dyn Surface + Send>);

impl Surface for PlatformSurface {
    fn show(&mut self, area: Area, settings: &ehviewer_signin::web_page::Settings, url: &str) {
        self.0.show(area, settings, url);
    }

    fn place(&mut self, area: Area) {
        self.0.place(area);
    }

    fn go_back(&mut self) {
        self.0.go_back();
    }

    fn load_url(&mut self, url: &str) {
        self.0.load_url(url);
    }

    fn remove(&mut self) {
        self.0.remove();
    }
}

struct PlatformCookies(Box<dyn Cookies + Send>);

impl Cookies for PlatformCookies {
    fn cloudflare_bypassed(&self) -> bool {
        self.0.cloudflare_bypassed()
    }

    fn signed_in(&self) -> bool {
        self.0.signed_in()
    }

    fn flush(&self) {
        self.0.flush();
    }
}

type PageScreen = Screen<PlatformSurface, PlatformCookies>;

/// The model of the `WebView` sign-in screen.
pub struct WebViewSignInModel {
    account: std::sync::Arc<dyn crate::env::Account>,
    screen: Option<PageScreen>,
    events: UnboundedReceiver<Event>,
    handoff: Option<Box<dyn Handoff>>,
    scope: Scope<Message>,
    slot: Slot,
    commands: Vec<Command>,
    changes: Changes,
}

impl fmt::Debug for WebViewSignInModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebViewSignInModel")
            .field("view", &self.view())
            .finish_non_exhaustive()
    }
}

impl WebViewSignInModel {
    /// The model of a screen that starts: it opens the page and begins the
    /// session's sign-in.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        let (sender, events) = unbounded_channel();
        let sink: Sink = std::sync::Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let page = context.env.web_pages().and_then(|pages| pages.open(sink));
        let mut model = Self {
            account: context.env.account(),
            screen: None,
            events,
            handoff: None,
            scope: Scope::new(context.env.handle()),
            slot: Slot::default(),
            commands: Vec::new(),
            changes: context.changes.clone(),
        };
        if let Some(WebPage {
            surface,
            cookies,
            settings,
        }) = page
        {
            let mut screen =
                Screen::new(PlatformSurface(surface), PlatformCookies(cookies), settings);
            let requests = screen.launched();
            model.screen = Some(screen);
            model.run(requests);
        } else {
            model.commands.push(Command::Pop);
        }
        model
    }

    /// What the screen shows now.
    #[must_use]
    pub fn view(&self) -> View {
        self.screen.as_ref().map_or(
            View {
                available: false,
                shown: false,
                loading: Loading::Initializing,
                can_go_back: false,
                failure: None,
            },
            |screen| View {
                available: true,
                shown: screen.shown(),
                loading: screen.page().loading(),
                can_go_back: screen.page().can_go_back(),
                failure: screen.page().failure(),
            },
        )
    }

    /// Gives the `WebView` the area of the screen it fills, in pixels; the
    /// page is shown once the session's sign-in began and the area is known.
    pub fn place(&mut self, area: Area) {
        if let Some(screen) = &mut self.screen {
            screen.place(area);
            self.changes.bump();
        }
    }

    /// The back action: navigates inside the page while it has history and
    /// returns `true`; otherwise returns `false` and the stack pops.
    pub fn back(&mut self) -> bool {
        self.screen.as_mut().is_some_and(PageScreen::back)
    }

    fn run(&mut self, requests: Vec<Request>) {
        for request in requests {
            match request {
                Request::BeginSignIn => {
                    let work = self.account.begin_web_sign_in();
                    self.scope
                        .spawn(&self.slot, async move { Message::Begun(work.await) });
                }
                Request::DisableDesktopSite => {
                    if self.account.disable_desktop_site().is_err() {
                        log::warn!("The Desktop site setting could not be stored");
                    }
                }
                Request::CompleteSignIn => {
                    if let Some(handoff) = self.handoff.take() {
                        let work = handoff.complete();
                        self.scope
                            .spawn(&self.slot, async move { Message::Completed(work.await) });
                    }
                }
                Request::PopBack => self.commands.push(Command::Pop),
            }
        }
    }

    fn finished(&mut self, message: Message) {
        let Some(screen) = &mut self.screen else {
            return;
        };
        let requests = match message {
            Message::Begun(Ok(handoff)) => {
                self.handoff = Some(handoff);
                screen.attempt_begun()
            }
            Message::Begun(Err(_)) => {
                log::warn!("The session could not begin a sign-in");
                self.commands.push(Command::Pop);
                return;
            }
            Message::Completed(result) => {
                let outcome = match result {
                    Ok(true) => {
                        self.commands.push(Command::SignedIn);
                        Outcome::Committed
                    }
                    Ok(false) => Outcome::Superseded,
                    Err(_) => {
                        log::warn!("Session handoff failed");
                        Outcome::Failed
                    }
                };
                screen.sign_in_finished(outcome)
            }
        };
        self.run(requests);
    }
}

impl Drop for WebViewSignInModel {
    fn drop(&mut self) {
        if let Some(screen) = &mut self.screen {
            screen.leave();
        }
    }
}

impl Model for WebViewSignInModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        let mut moved = false;
        while let Ok(event) = self.events.try_recv() {
            moved = true;
            if let Some(screen) = &mut self.screen {
                let requests = screen.event(event);
                self.run(requests);
            }
        }
        while let Some(message) = self.scope.try_next() {
            moved = true;
            self.finished(message);
        }
        if moved {
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}

    fn handles_back(&self) -> bool {
        self.screen
            .as_ref()
            .is_some_and(|screen| screen.shown() && screen.page().can_go_back())
    }

    fn back(&mut self) -> bool {
        Self::back(self)
    }
}

#[cfg(test)]
mod tests;
