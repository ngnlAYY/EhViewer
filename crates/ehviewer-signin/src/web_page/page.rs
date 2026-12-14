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

/// A main-frame error the platform reported.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Failure {
    /// The `WebViewClient.ERROR_*` code.
    pub code: i32,
}

/// What the platform's page callbacks report.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    /// A page started loading.
    Started {
        /// The page's URL.
        url: String,
    },
    /// The load progress of the page, 0 to 100.
    Progress {
        /// Percent loaded.
        percent: u8,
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
    /// The main frame failed to load.
    Failed(Failure),
}

/// Where the page is in loading.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Loading {
    /// Nothing loaded yet.
    Initializing,
    /// A page loads.
    Loading {
        /// Percent loaded, 0 to 100.
        percent: u8,
    },
    /// The page finished.
    Finished,
}

/// What the events say about the page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    loading: Loading,
    can_go_back: bool,
    url: Option<String>,
    failure: Option<Failure>,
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
            loading: Loading::Initializing,
            can_go_back: false,
            url: None,
            failure: None,
        }
    }

    /// Applies one event. A page that started loading begins at 0 percent and
    /// drops the last failure; progress after the page finished is ignored.
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Started { url } => {
                self.loading = Loading::Loading { percent: 0 };
                self.url = Some(url);
                self.failure = None;
            }
            Event::Progress { percent } => {
                if self.loading != Loading::Finished {
                    self.loading = Loading::Loading {
                        percent: percent.min(100),
                    };
                }
            }
            Event::Finished { url } => {
                self.loading = Loading::Finished;
                self.url = Some(url);
            }
            Event::History { can_go_back } => self.can_go_back = can_go_back,
            Event::Failed(failure) => self.failure = Some(failure),
        }
    }

    /// Where loading is.
    #[must_use]
    pub const fn loading(&self) -> Loading {
        self.loading
    }

    /// Whether the page is not finished.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        self.loading != Loading::Finished
    }

    /// Whether back leaves a page of the history instead of the screen.
    #[must_use]
    pub const fn can_go_back(&self) -> bool {
        self.can_go_back
    }

    /// The URL of the latest page that started or finished.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The main-frame failure of the current load, if any.
    #[must_use]
    pub const fn failure(&self) -> Option<Failure> {
        self.failure
    }
}
