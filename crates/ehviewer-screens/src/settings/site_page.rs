//! The site's own pages in a `WebView`: the account's tag subscriptions and
//! the site's configuration.
//!
//! [`SitePageModel`] opens the platform's page (`WebPages`) on the URL of the
//! gallery site the setting names, read when the screen starts. The page's
//! events give its loading state and whether back navigates inside it. The
//! configuration page also has an apply button, which runs the page's own
//! apply control and leaves, and shows the apply tip when it opens; leaving
//! it writes the cookies to persistent storage. Leaving the back stack removes
//! the `WebView`. A host without a `WebView` makes the screen leave at once.

use std::fmt;

use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::GallerySite;
use ehviewer_signin::web_page::{Area, Event, Failure, Loading, Page};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::env::{Configuration, Cookies, Settings, Sink, Surface, WebPage};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::view::Changes;

/// The script that presses the configuration page's apply control.
const APPLY_SCRIPT: &str = "javascript:(function(){var apply = document.getElementById(\"apply\").children[0];apply.click();})();";

/// Which page of the site the screen shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SitePage {
    /// The account's tag subscriptions.
    MyTags,
    /// The site's configuration.
    UserConfig,
}

/// A message shown once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The configuration page's changes apply when its apply control is
    /// pressed.
    ApplyTip,
}

/// What the screen shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact the screen reads"
)]
pub struct View {
    /// The page the screen shows.
    pub page: SitePage,
    /// Whether the platform opened a `WebView` for the page.
    pub available: bool,
    /// Whether the `WebView` is on the screen.
    pub shown: bool,
    /// The page's loading state.
    pub loading: Loading,
    /// Whether back navigates inside the page.
    pub can_go_back: bool,
    /// The failure the page last reported, until the next page starts.
    pub failure: Option<Failure>,
    /// Whether the apply button shows.
    pub can_apply: bool,
    /// The message to show.
    pub notice: Option<Notice>,
}

/// The platform's page and the URL it shows.
struct Opened {
    surface: Box<dyn Surface + Send>,
    cookies: Box<dyn Cookies + Send>,
    settings: Settings,
    url: String,
}

/// The model of a site page.
pub struct SitePageModel {
    page: SitePage,
    opened: Option<Opened>,
    events: UnboundedReceiver<Event>,
    state: Page,
    shown: bool,
    notice: Option<Notice>,
    commands: Vec<Command>,
    changes: Changes,
}

impl fmt::Debug for SitePageModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SitePageModel")
            .field("view", &self.view())
            .finish_non_exhaustive()
    }
}

fn url(config: &dyn Configuration, page: SitePage) -> String {
    let site = if config.number(catalog::GALLERY_SITE) == 1 {
        GallerySite::ExHentai
    } else {
        GallerySite::Public
    };
    match page {
        SitePage::MyTags => site.my_tags_url(),
        SitePage::UserConfig => site.user_config_url(),
    }
}

impl SitePageModel {
    /// The screen of `page`: it opens the platform's page.
    #[must_use]
    pub fn new(context: &Context, page: SitePage) -> Self {
        let (sender, events) = unbounded_channel();
        let sink: Sink = std::sync::Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let opened = context
            .env
            .web_pages()
            .and_then(|pages| pages.open(sink))
            .map(
                |WebPage {
                     surface,
                     cookies,
                     settings,
                 }| Opened {
                    surface,
                    cookies,
                    settings,
                    url: url(&*context.env.configuration(), page),
                },
            );
        Self {
            page,
            commands: if opened.is_none() {
                vec![Command::Pop]
            } else {
                Vec::new()
            },
            opened,
            events,
            state: Page::new(),
            shown: false,
            notice: (page == SitePage::UserConfig).then_some(Notice::ApplyTip),
            changes: context.changes.clone(),
        }
    }

    /// What the screen shows now.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            page: self.page,
            available: self.opened.is_some(),
            shown: self.shown,
            loading: self.state.loading(),
            can_go_back: self.state.can_go_back(),
            failure: self.state.failure(),
            can_apply: self.page == SitePage::UserConfig,
            notice: self.notice,
        }
    }

    /// Gives the `WebView` the area of the screen it fills, in pixels; the
    /// first area shows the page, every later one moves it.
    pub fn place(&mut self, area: Area) {
        if let Some(opened) = &mut self.opened {
            if self.shown {
                opened.surface.place(area);
            } else {
                opened.surface.show(area, &opened.settings, &opened.url);
                self.shown = true;
            }
            self.changes.bump();
        }
    }

    /// The back action: navigates inside the page while it has history and
    /// returns `true`; otherwise returns `false` and the stack pops.
    pub fn back(&mut self) -> bool {
        match &mut self.opened {
            Some(opened) if self.shown && self.state.can_go_back() => {
                opened.surface.go_back();
                true
            }
            _ => false,
        }
    }

    /// The apply button: presses the page's apply control and leaves.
    pub fn apply(&mut self) {
        if self.page != SitePage::UserConfig {
            return;
        }
        if let Some(opened) = &mut self.opened
            && self.shown
        {
            opened.surface.load_url(APPLY_SCRIPT);
        }
        self.commands.push(Command::Pop);
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }
}

impl Drop for SitePageModel {
    fn drop(&mut self) {
        if let Some(opened) = &mut self.opened {
            if self.page == SitePage::UserConfig {
                opened.cookies.flush();
            }
            if self.shown {
                opened.surface.remove();
            }
        }
    }
}

impl Model for SitePageModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        let mut moved = false;
        while let Ok(event) = self.events.try_recv() {
            moved = true;
            self.state.apply(event);
        }
        if moved {
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}

    fn handles_back(&self) -> bool {
        self.opened.is_some() && self.shown && self.state.can_go_back()
    }

    fn back(&mut self) -> bool {
        Self::back(self)
    }
}
