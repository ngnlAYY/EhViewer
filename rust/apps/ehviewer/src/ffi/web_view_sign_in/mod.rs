//! The surface of the `WebView` sign-in screen: the handle of its entry.

use std::sync::Arc;

use ehviewer_screens::web_view_sign_in::{View, WebViewSignInModel};
use ehviewer_signin::web_page::{Area, Loading};

use super::access::Access;
use super::shell::Shell;

/// Where the page is in loading.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum PageLoading {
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

impl From<Loading> for PageLoading {
    fn from(loading: Loading) -> Self {
        match loading {
            Loading::Initializing => Self::Initializing,
            Loading::Loading { percent } => Self::Loading { percent },
            Loading::Finished => Self::Finished,
        }
    }
}

/// The rectangle of the window the page fills, in pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PageArea {
    /// The left edge.
    pub left: i32,
    /// The top edge.
    pub top: i32,
    /// The width.
    pub width: i32,
    /// The height.
    pub height: i32,
}

/// What the `WebView` sign-in screen shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct WebViewSignInSnapshot {
    /// The platform has a `WebView` for the page.
    pub available: bool,
    /// The `WebView` is on the screen.
    pub shown: bool,
    /// The page's loading state.
    pub loading: PageLoading,
    /// Back navigates inside the page.
    pub can_go_back: bool,
    /// The `WebViewClient.ERROR_*` code the page last reported.
    pub failure_code: Option<i32>,
}

impl From<View> for WebViewSignInSnapshot {
    fn from(view: View) -> Self {
        Self {
            available: view.available,
            shown: view.shown,
            loading: view.loading.into(),
            can_go_back: view.can_go_back,
            failure_code: view.failure.map(|failure| failure.code),
        }
    }
}

/// The handle of a `WebView` sign-in screen's entry. The platform's
/// `WebView` reports its page events to the model itself; the screen gives
/// it the area it fills.
#[derive(uniffi::Object)]
pub struct WebViewSignInScreen {
    access: Access,
}

#[uniffi::export]
impl WebViewSignInScreen {
    /// The handle of the `WebView` sign-in screen at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<WebViewSignInSnapshot> {
        self.access
            .read::<WebViewSignInModel, _>(|model| model.view().into())
    }

    /// The area of the window the page fills; the `WebView` shows once the
    /// session's sign-in began and the area is known, and moves when the area
    /// changes.
    pub fn place(&self, area: PageArea) {
        let area = Area {
            left: area.left,
            top: area.top,
            width: area.width,
            height: area.height,
        };
        let _ = self
            .access
            .write::<WebViewSignInModel, _>(|model| model.place(area));
    }
}

#[cfg(test)]
mod tests;
