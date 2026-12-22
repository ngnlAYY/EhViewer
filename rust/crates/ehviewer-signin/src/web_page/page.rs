//! The sign-in page's geometry, settings, events and loading state.

use ehviewer_net::http_defaults::user_agent;

/// The page the site signs in on.
pub const SIGN_IN_URL: &str = "https://forums.e-hentai.org/index.php?act=Login";

/// A rectangle in pixels of the activity's window, from its top-left corner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Area {
    /// Distance from the left edge.
    pub left: i32,
    /// Distance from the top edge.
    pub top: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

impl Area {
    /// Whether the rectangle holds no pixel: the page is out of sight.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// How the `WebView` is configured.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settings {
    /// Pinch zoom is on.
    pub built_in_zoom_controls: bool,
    /// The on-screen zoom buttons are shown.
    pub display_zoom_controls: bool,
    /// Scripts run.
    pub javascript_enabled: bool,
    /// The `User-Agent` the page sees.
    pub user_agent: String,
}

impl Settings {
    /// Pinch zoom without its buttons and scripts on, with the mobile
    /// `User-Agent` of the `WebView` package `web_view_version`: the site's
    /// bot check accepts only that one, whatever the "Desktop site" setting
    /// says.
    #[must_use]
    pub fn new(web_view_version: &str) -> Self {
        Self {
            built_in_zoom_controls: true,
            display_zoom_controls: false,
            javascript_enabled: true,
            user_agent: user_agent(web_view_version, false),
        }
    }
}

/// What the platform's page callbacks report.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    /// A page started loading.
    Started {
        /// The page's URL.
        url: String,
    },
    /// A page finished loading.
    Finished {
        /// The page's URL.
        url: String,
    },
    /// The visited history changed.
    History {
        /// The `WebView` has a page to go back to.
        can_go_back: bool,
    },
    /// The renderer of the `WebView` crashed or was killed: the platform
    /// destroyed the view, and nothing is left to act on.
    Gone,
}

/// What the events say about the page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    finished: bool,
    can_go_back: bool,
    gone: bool,
    url: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

impl Page {
    /// A page that has not loaded.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            finished: false,
            can_go_back: false,
            gone: false,
            url: None,
        }
    }

    /// Applies one event.
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Started { url } => {
                self.finished = false;
                self.gone = false;
                self.url = Some(url);
            }
            Event::Finished { url } => {
                self.finished = true;
                self.url = Some(url);
            }
            Event::History { can_go_back } => self.can_go_back = can_go_back,
            Event::Gone => {
                self.gone = true;
                self.can_go_back = false;
            }
        }
    }

    /// Whether the page is not finished.
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        !self.finished
    }

    /// Whether back leaves a page of the history instead of the screen.
    #[must_use]
    pub const fn can_go_back(&self) -> bool {
        self.can_go_back
    }

    /// Whether the `WebView` was destroyed with no page started since.
    #[must_use]
    pub const fn is_gone(&self) -> bool {
        self.gone
    }

    /// The URL of the latest page that started or finished.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}
